//! Pages : création, lecture, modification, corbeille, recherche, versions.

use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

/// Intervalle minimal entre deux versions conservées d'une même page.
const VERSION_INTERVAL_SECS: i64 = 10 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub id: String,
    pub space: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub cover_media: Option<String>,
    /// Document de l'éditeur (JSON TipTap).
    pub content: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

/// Version allégée pour les listes (sans le contenu complet).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PageSummary {
    pub id: String,
    pub space: String,
    pub title: String,
    pub icon: Option<String>,
    pub cover_media: Option<String>,
    pub excerpt: String,
    pub updated_at: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPage {
    pub space: String,
    pub parent_id: Option<String>,
    pub title: Option<String>,
    pub icon: Option<String>,
    pub content: Option<serde_json::Value>,
    pub content_text: Option<String>,
}

/// Modification partielle : seuls les champs fournis changent.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagePatch {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub cover_media: Option<Option<String>>,
    pub content: Option<serde_json::Value>,
    pub content_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub id: String,
    pub space: String,
    pub title: String,
    pub snippet: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PageVersion {
    pub id: String,
    pub title: String,
    pub actor: String,
    pub created_at: String,
}

const PAGE_COLS: &str =
    "id, space, parent_id, title, icon, cover_media, content, created_at, updated_at, deleted_at";

fn row_to_page(r: &Row) -> rusqlite::Result<Page> {
    let content: String = r.get(6)?;
    Ok(Page {
        id: r.get(0)?,
        space: r.get(1)?,
        parent_id: r.get(2)?,
        title: r.get(3)?,
        icon: r.get(4)?,
        cover_media: r.get(5)?,
        content: serde_json::from_str(&content).unwrap_or(serde_json::Value::Null),
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        deleted_at: r.get(9)?,
    })
}

fn excerpt(text: &str) -> String {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = t.chars().take(160).collect();
    if t.chars().count() > 160 {
        out.push('…');
    }
    out
}

fn validate_space(space: &str) -> Result<()> {
    let ok = !space.is_empty()
        && space.len() <= 40
        && space
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(format!("espace « {space} »")))
    }
}

/// Convertit une saisie libre en requête FTS5 sûre : chaque mot devient un
/// préfixe entre guillemets (« egy anc » trouve « Égypte ancienne »).
fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(12)
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

impl Atlas {
    pub fn create_page(&self, new: NewPage, actor: &Actor) -> Result<Page> {
        validate_space(&new.space)?;
        let conn = self.conn();
        let id = new_id();
        let ts = now();
        let content = new
            .content
            .unwrap_or_else(|| serde_json::json!({"type": "doc", "content": []}));
        conn.execute(
            "INSERT INTO pages (id, space, parent_id, title, icon, content, content_text, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                id,
                new.space,
                new.parent_id,
                new.title.unwrap_or_default(),
                new.icon,
                serde_json::to_string(&content)?,
                new.content_text.unwrap_or_default(),
                ts
            ],
        )?;
        let page = conn.query_row(
            &format!("SELECT {PAGE_COLS} FROM pages WHERE id = ?1"),
            [&id],
            row_to_page,
        )?;
        log(
            &conn,
            actor,
            "page",
            &id,
            "create",
            None,
            Some(&serde_json::to_value(&page)?),
        )?;
        Ok(page)
    }

    pub fn get_page(&self, id: &str) -> Result<Page> {
        let conn = self.conn();
        conn.query_row(
            &format!("SELECT {PAGE_COLS} FROM pages WHERE id = ?1"),
            [id],
            row_to_page,
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("page {id}")))
    }

    /// Pages d'un espace, les plus récemment modifiées d'abord.
    pub fn list_pages(&self, space: &str, include_deleted: bool) -> Result<Vec<PageSummary>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, space, title, icon, cover_media, content_text, updated_at FROM pages
             WHERE space = ?1 AND (?2 OR deleted_at IS NULL)
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![space, include_deleted], |r| {
            let text: String = r.get(5)?;
            Ok(PageSummary {
                id: r.get(0)?,
                space: r.get(1)?,
                title: r.get(2)?,
                icon: r.get(3)?,
                cover_media: r.get(4)?,
                excerpt: excerpt(&text),
                updated_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Pages récentes, tous espaces confondus.
    pub fn recent_pages(&self, limit: u32) -> Result<Vec<PageSummary>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, space, title, icon, cover_media, content_text, updated_at FROM pages
             WHERE deleted_at IS NULL ORDER BY updated_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            let text: String = r.get(5)?;
            Ok(PageSummary {
                id: r.get(0)?,
                space: r.get(1)?,
                title: r.get(2)?,
                icon: r.get(3)?,
                cover_media: r.get(4)?,
                excerpt: excerpt(&text),
                updated_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn update_page(&self, id: &str, patch: PagePatch, actor: &Actor) -> Result<Page> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let before = tx
            .query_row(
                &format!("SELECT {PAGE_COLS} FROM pages WHERE id = ?1"),
                [id],
                row_to_page,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("page {id}")))?;

        // Conserver une version de l'état précédent si la dernière est ancienne.
        let content_changes = patch.content.is_some() || patch.title.is_some();
        if content_changes {
            let last: Option<String> = tx
                .query_row(
                    "SELECT created_at FROM page_versions WHERE page_id = ?1 ORDER BY created_at DESC LIMIT 1",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            let due = match last.and_then(|t| chrono::DateTime::parse_from_rfc3339(&t).ok()) {
                None => true,
                Some(t) => {
                    (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_seconds()
                        >= VERSION_INTERVAL_SECS
                }
            };
            // Une modification par une IA est toujours précédée d'une version.
            if due || matches!(actor, Actor::Ai(_)) {
                tx.execute(
                    "INSERT INTO page_versions (id, page_id, title, content, actor, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![new_id(), id, before.title, serde_json::to_string(&before.content)?, actor.as_str(), now()],
                )?;
            }
        }

        let ts = now();
        if let Some(t) = &patch.title {
            tx.execute("UPDATE pages SET title = ?2 WHERE id = ?1", params![id, t])?;
        }
        if let Some(icon) = &patch.icon {
            tx.execute(
                "UPDATE pages SET icon = ?2 WHERE id = ?1",
                params![id, icon],
            )?;
        }
        if let Some(cover) = &patch.cover_media {
            tx.execute(
                "UPDATE pages SET cover_media = ?2 WHERE id = ?1",
                params![id, cover],
            )?;
        }
        if let Some(c) = &patch.content {
            tx.execute(
                "UPDATE pages SET content = ?2, content_text = ?3 WHERE id = ?1",
                params![
                    id,
                    serde_json::to_string(c)?,
                    patch.content_text.clone().unwrap_or_default()
                ],
            )?;
            // Liens internes ([[…]]) : recalculés pour les liens retour.
            tx.execute("DELETE FROM page_links WHERE source_id = ?1", [id])?;
            for target in crate::culture::extract_links(c) {
                if target != id {
                    tx.execute(
                        "INSERT OR IGNORE INTO page_links (source_id, target_id) VALUES (?1, ?2)",
                        params![id, target],
                    )?;
                }
            }
        }
        tx.execute(
            "UPDATE pages SET updated_at = ?2 WHERE id = ?1",
            params![id, ts],
        )?;
        let after = tx.query_row(
            &format!("SELECT {PAGE_COLS} FROM pages WHERE id = ?1"),
            [id],
            row_to_page,
        )?;
        log(
            &tx,
            actor,
            "page",
            id,
            "update",
            Some(&serde_json::to_value(&before)?),
            Some(&serde_json::to_value(&after)?),
        )?;
        tx.commit()?;
        Ok(after)
    }

    /// Envoie la page à la corbeille (récupérable).
    pub fn trash_page(&self, id: &str, actor: &Actor) -> Result<()> {
        let conn = self.conn();
        let n = conn.execute(
            "UPDATE pages SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now()],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("page {id}")));
        }
        log(&conn, actor, "page", id, "trash", None, None)
    }

    pub fn restore_page(&self, id: &str, actor: &Actor) -> Result<()> {
        let conn = self.conn();
        conn.execute("UPDATE pages SET deleted_at = NULL WHERE id = ?1", [id])?;
        log(&conn, actor, "page", id, "restore", None, None)
    }

    /// Suppression définitive. Réservée à la personne : une IA ne peut que
    /// mettre à la corbeille.
    pub fn delete_page_forever(&self, id: &str, actor: &Actor) -> Result<()> {
        if !matches!(actor, Actor::User) {
            return Err(Error::Invalid(
                "seule la personne peut supprimer définitivement".into(),
            ));
        }
        let conn = self.conn();
        let before = conn
            .query_row(
                &format!("SELECT {PAGE_COLS} FROM pages WHERE id = ?1"),
                [id],
                row_to_page,
            )
            .optional()?;
        conn.execute(
            "UPDATE pages SET parent_id = NULL WHERE parent_id = ?1",
            [id],
        )?;
        conn.execute("DELETE FROM pages WHERE id = ?1", [id])?;
        log(
            &conn,
            actor,
            "page",
            id,
            "delete",
            before
                .map(|p| serde_json::to_value(p))
                .transpose()?
                .as_ref(),
            None,
        )
    }

    pub fn search_pages(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        let Some(q) = fts_query(query) else {
            return Ok(vec![]);
        };
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT p.id, p.space, p.title,
                    snippet(pages_fts, 1, '[[', ']]', '…', 12),
                    p.updated_at
             FROM pages_fts JOIN pages p ON p.rowid = pages_fts.rowid
             WHERE pages_fts MATCH ?1 AND p.deleted_at IS NULL
             ORDER BY bm25(pages_fts, 4.0, 1.0)
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![q, limit], |r| {
            Ok(SearchHit {
                id: r.get(0)?,
                space: r.get(1)?,
                title: r.get(2)?,
                snippet: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn page_versions(&self, page_id: &str) -> Result<Vec<PageVersion>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, title, actor, created_at FROM page_versions WHERE page_id = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([page_id], |r| {
            Ok(PageVersion {
                id: r.get(0)?,
                title: r.get(1)?,
                actor: r.get(2)?,
                created_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Restaure une version : l'état actuel est lui-même conservé avant.
    pub fn restore_version(&self, version_id: &str, actor: &Actor) -> Result<Page> {
        let (page_id, title, content): (String, String, String) = {
            let conn = self.conn();
            conn.query_row(
                "SELECT page_id, title, content FROM page_versions WHERE id = ?1",
                [version_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("version {version_id}")))?
        };
        let content: serde_json::Value = serde_json::from_str(&content)?;
        let text = doc_text(&content);
        // Forcer une version de l'état courant.
        {
            let conn = self.conn();
            let cur = conn.query_row(
                &format!("SELECT {PAGE_COLS} FROM pages WHERE id = ?1"),
                [&page_id],
                row_to_page,
            )?;
            conn.execute(
                "INSERT INTO page_versions (id, page_id, title, content, actor, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![new_id(), page_id, cur.title, serde_json::to_string(&cur.content)?, actor.as_str(), now()],
            )?;
        }
        self.update_page(
            &page_id,
            PagePatch {
                title: Some(title),
                content: Some(content),
                content_text: Some(text),
                ..Default::default()
            },
            actor,
        )
    }
}

/// Extrait le texte brut d'un document TipTap (pour la recherche).
pub fn doc_text(doc: &serde_json::Value) -> String {
    fn walk(v: &serde_json::Value, out: &mut String) {
        if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
            out.push_str(t);
        }
        if let Some(children) = v.get("content").and_then(|c| c.as_array()) {
            for c in children {
                walk(c, out);
            }
            if v.get("type")
                .and_then(|t| t.as_str())
                .is_some_and(|t| t != "text")
            {
                out.push('\n');
            }
        }
    }
    let mut s = String::new();
    walk(doc, &mut s);
    s
}

pub(crate) fn log(
    conn: &rusqlite::Connection,
    actor: &Actor,
    entity: &str,
    entity_id: &str,
    op: &str,
    before: Option<&serde_json::Value>,
    after: Option<&serde_json::Value>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO change_log (at, actor, entity, entity_id, op, before, after) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            now(),
            actor.as_str(),
            entity,
            entity_id,
            op,
            before.map(|v| v.to_string()),
            after.map(|v| v.to_string())
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> (tempfile::TempDir, Atlas) {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        (d, a)
    }

    fn doc(text: &str) -> serde_json::Value {
        serde_json::json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":text}]}]})
    }

    #[test]
    fn create_update_search_trash() {
        let (_d, a) = atlas();
        let p = a
            .create_page(
                NewPage {
                    space: "notes".into(),
                    title: Some("Égypte ancienne".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let body = doc("Hatchepsout fut une pharaonne de la XVIIIe dynastie.");
        a.update_page(
            &p.id,
            PagePatch {
                content: Some(body.clone()),
                content_text: Some(doc_text(&body)),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();

        // Recherche insensible aux accents et par préfixe.
        let hits = a.search_pages("egypte", 10).unwrap();
        assert_eq!(hits.len(), 1);
        let hits = a.search_pages("pharaon", 10).unwrap();
        assert_eq!(hits[0].id, p.id);
        assert!(hits[0].snippet.contains("[["));

        assert_eq!(a.list_pages("notes", false).unwrap().len(), 1);
        a.trash_page(&p.id, &Actor::User).unwrap();
        assert!(a.list_pages("notes", false).unwrap().is_empty());
        assert!(a.search_pages("egypte", 10).unwrap().is_empty());
        a.restore_page(&p.id, &Actor::User).unwrap();
        assert_eq!(a.list_pages("notes", false).unwrap().len(), 1);
    }

    #[test]
    fn ai_cannot_delete_forever_and_edits_are_versioned() {
        let (_d, a) = atlas();
        let p = a
            .create_page(
                NewPage {
                    space: "notes".into(),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let ai = Actor::Ai("claude".into());
        assert!(a.delete_page_forever(&p.id, &ai).is_err());
        a.update_page(
            &p.id,
            PagePatch {
                title: Some("Par l'IA".into()),
                ..Default::default()
            },
            &ai,
        )
        .unwrap();
        a.update_page(
            &p.id,
            PagePatch {
                title: Some("Encore".into()),
                ..Default::default()
            },
            &ai,
        )
        .unwrap();
        assert_eq!(a.page_versions(&p.id).unwrap().len(), 2);
        let v = a.page_versions(&p.id).unwrap().pop().unwrap(); // la plus ancienne
        let restored = a.restore_version(&v.id, &Actor::User).unwrap();
        assert_eq!(restored.title, "");
    }

    #[test]
    fn null_clears_a_field() {
        let (_d, a) = atlas();
        let p = a
            .create_page(
                NewPage {
                    space: "notes".into(),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let set: PagePatch = serde_json::from_str(r#"{"coverMedia":"x.png"}"#).unwrap();
        assert_eq!(
            a.update_page(&p.id, set, &Actor::User)
                .unwrap()
                .cover_media
                .as_deref(),
            Some("x.png")
        );
        let keep: PagePatch = serde_json::from_str(r#"{"title":"T"}"#).unwrap();
        assert_eq!(
            a.update_page(&p.id, keep, &Actor::User)
                .unwrap()
                .cover_media
                .as_deref(),
            Some("x.png")
        );
        let clear: PagePatch = serde_json::from_str(r#"{"coverMedia":null}"#).unwrap();
        assert_eq!(
            a.update_page(&p.id, clear, &Actor::User)
                .unwrap()
                .cover_media,
            None
        );
    }

    #[test]
    fn hostile_search_input_is_safe() {
        let (_d, a) = atlas();
        for q in ["\"", "AND OR NOT", "*", "a\"b", "()", "NEAR(", ""] {
            a.search_pages(q, 5).unwrap();
        }
    }

    #[test]
    fn invalid_space_rejected() {
        let (_d, a) = atlas();
        assert!(a
            .create_page(
                NewPage {
                    space: "Notes Perso".into(),
                    ..Default::default()
                },
                &Actor::User
            )
            .is_err());
    }
}
