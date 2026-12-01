//! Pense-bête : tout ce qui passe par la tête, noté en une seconde.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::pages::{log, NewPage};
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

/// Catégories facultatives.
pub const KINDS: &[&str] = &[
    "achat", "video", "idee", "question", "tache", "sujet", "info",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub id: String,
    pub text: String,
    pub kind: Option<String>,
    pub done_at: Option<String>,
    /// Où la note a été rangée (« page:<id> »), le cas échéant.
    pub moved_to: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxPatch {
    pub text: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub kind: Option<Option<String>>,
    pub done: Option<bool>,
}

const COLS: &str = "id, text, kind, done_at, moved_to, created_at";

fn row(r: &rusqlite::Row) -> rusqlite::Result<InboxItem> {
    Ok(InboxItem {
        id: r.get(0)?,
        text: r.get(1)?,
        kind: r.get(2)?,
        done_at: r.get(3)?,
        moved_to: r.get(4)?,
        created_at: r.get(5)?,
    })
}

fn check_kind(kind: &Option<String>) -> Result<()> {
    match kind {
        Some(k) if !KINDS.contains(&k.as_str()) => {
            Err(Error::Invalid(format!("catégorie « {k} »")))
        }
        _ => Ok(()),
    }
}

impl Atlas {
    /// Notes à traiter d'abord (les plus récentes en haut), puis celles faites.
    pub fn inbox_list(&self, include_done: bool) -> Result<Vec<InboxItem>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM inbox WHERE deleted_at IS NULL AND moved_to IS NULL AND (?1 OR done_at IS NULL)
             ORDER BY done_at IS NOT NULL, COALESCE(done_at, created_at) DESC"
        ))?;
        let rows = stmt.query_map([include_done], row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn inbox_add(&self, text: &str, kind: Option<String>, actor: &Actor) -> Result<InboxItem> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("note vide".into()));
        }
        check_kind(&kind)?;
        let conn = self.conn();
        let id = new_id();
        let ts = now();
        conn.execute(
            "INSERT INTO inbox (id, text, kind, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, text, kind, ts],
        )?;
        log(&conn, actor, "inbox", &id, "create", None, None)?;
        Ok(conn.query_row(
            &format!("SELECT {COLS} FROM inbox WHERE id = ?1"),
            [&id],
            row,
        )?)
    }

    pub fn inbox_update(&self, id: &str, patch: InboxPatch, actor: &Actor) -> Result<InboxItem> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id FROM inbox WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("note {id}")))?;
        if let Some(t) = &patch.text {
            if t.trim().is_empty() {
                return Err(Error::Invalid("note vide".into()));
            }
            conn.execute(
                "UPDATE inbox SET text = ?2 WHERE id = ?1",
                params![id, t.trim()],
            )?;
        }
        if let Some(k) = &patch.kind {
            check_kind(k)?;
            conn.execute("UPDATE inbox SET kind = ?2 WHERE id = ?1", params![id, k])?;
        }
        if let Some(done) = patch.done {
            conn.execute(
                "UPDATE inbox SET done_at = ?2 WHERE id = ?1",
                params![id, if done { Some(now()) } else { None }],
            )?;
        }
        conn.execute(
            "UPDATE inbox SET updated_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        log(&conn, actor, "inbox", id, "update", None, None)?;
        Ok(conn.query_row(
            &format!("SELECT {COLS} FROM inbox WHERE id = ?1"),
            [id],
            row,
        )?)
    }

    pub fn inbox_delete(&self, id: &str, actor: &Actor) -> Result<()> {
        let conn = self.conn();
        conn.execute(
            "UPDATE inbox SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        log(&conn, actor, "inbox", id, "delete", None, None)
    }

    /// Range la note dans un espace : une page est créée avec son texte comme
    /// titre, et la note quitte le pense-bête (sans être effacée).
    pub fn inbox_move_to_page(&self, id: &str, space: &str, actor: &Actor) -> Result<String> {
        let item = {
            let conn = self.conn();
            conn.query_row(
                &format!("SELECT {COLS} FROM inbox WHERE id = ?1 AND deleted_at IS NULL"),
                [id],
                row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("note {id}")))?
        };
        let page = self.create_page(
            NewPage {
                space: space.into(),
                title: Some(item.text.clone()),
                ..Default::default()
            },
            actor,
        )?;
        let conn = self.conn();
        conn.execute(
            "UPDATE inbox SET moved_to = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, format!("page:{}", page.id), now()],
        )?;
        log(&conn, actor, "inbox", id, "move", None, None)?;
        Ok(page.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_done_move() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let x = a
            .inbox_add("Acheter du thé", Some("achat".into()), &Actor::User)
            .unwrap();
        let y = a
            .inbox_add("Dossier : les langues construites", None, &Actor::User)
            .unwrap();
        assert!(a.inbox_add("  ", None, &Actor::User).is_err());
        assert!(a
            .inbox_add("x", Some("bidon".into()), &Actor::User)
            .is_err());
        a.inbox_update(
            &x.id,
            InboxPatch {
                done: Some(true),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        assert_eq!(a.inbox_list(false).unwrap().len(), 1);
        assert_eq!(a.inbox_list(true).unwrap().len(), 2);
        let page = a.inbox_move_to_page(&y.id, "notes", &Actor::User).unwrap();
        assert_eq!(
            a.get_page(&page).unwrap().title,
            "Dossier : les langues construites"
        );
        assert_eq!(a.inbox_list(true).unwrap().len(), 1);
    }
}
