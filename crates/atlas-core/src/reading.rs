//! Lectures : livres et chapitres. Un chapitre est une page (espace
//! « lecture ») avec vocabulaire, expressions, résumé et corrections.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::pages::NewPage;
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

pub const SPACE: &str = "lecture";
pub const STATUSES: &[&str] = &["a_lire", "en_cours", "termine"];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: String,
    pub subject_id: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub level: Option<String>,
    pub genre: Option<String>,
    pub cover_media: Option<String>,
    pub status: String,
    pub chapters_total: Option<i64>,
    pub objective: Option<String>,
    pub appreciation: Option<String>,
    pub chapters_done: i64,
    pub chapters_count: i64,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookInput {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub author: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub level: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub genre: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub cover_media: Option<Option<String>>,
    pub status: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub chapters_total: Option<Option<i64>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub objective: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub appreciation: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub page_id: String,
    pub book_id: String,
    pub number: i64,
    pub title: String,
    pub status: String,
    pub finished_at: Option<String>,
}

const BOOK_SELECT: &str = "SELECT b.id, b.subject_id, b.title, b.author, b.level, b.genre, b.cover_media, b.status, b.chapters_total, b.objective, b.appreciation,
    (SELECT COUNT(*) FROM chapters c JOIN pages p ON p.id = c.page_id WHERE c.book_id = b.id AND c.status = 'termine' AND p.deleted_at IS NULL),
    (SELECT COUNT(*) FROM chapters c JOIN pages p ON p.id = c.page_id WHERE c.book_id = b.id AND p.deleted_at IS NULL)
    FROM books b";

fn row_book(r: &rusqlite::Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        title: r.get(2)?,
        author: r.get(3)?,
        level: r.get(4)?,
        genre: r.get(5)?,
        cover_media: r.get(6)?,
        status: r.get(7)?,
        chapters_total: r.get(8)?,
        objective: r.get(9)?,
        appreciation: r.get(10)?,
        chapters_done: r.get(11)?,
        chapters_count: r.get(12)?,
    })
}

impl Atlas {
    pub fn list_books(&self) -> Result<Vec<Book>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "{BOOK_SELECT} WHERE b.deleted_at IS NULL ORDER BY CASE b.status WHEN 'en_cours' THEN 0 WHEN 'a_lire' THEN 1 ELSE 2 END, b.updated_at DESC"
        ))?;
        let rows = stmt.query_map([], row_book)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get_book(&self, id: &str) -> Result<Book> {
        let conn = self.conn();
        conn.query_row(&format!("{BOOK_SELECT} WHERE b.id = ?1"), [id], row_book)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("livre {id}")))
    }

    pub fn current_book_title(&self) -> Result<Option<String>> {
        Ok(self
            .list_books()?
            .into_iter()
            .find(|b| b.status == "en_cours")
            .map(|b| b.title))
    }

    pub fn create_book(&self, subject_id: Option<String>, input: BookInput) -> Result<Book> {
        let title = input
            .title
            .clone()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Error::Invalid("titre du livre".into()))?;
        let id = new_id();
        let ts = now();
        self.conn().execute(
            "INSERT INTO books (id, subject_id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, subject_id, title, ts],
        )?;
        self.update_book(
            &id,
            BookInput {
                title: None,
                ..input
            },
        )
    }

    pub fn update_book(&self, id: &str, input: BookInput) -> Result<Book> {
        {
            let conn = self.conn();
            let set = |col: &str, v: &Option<Option<String>>| -> Result<()> {
                if let Some(v) = v {
                    conn.execute(
                        &format!("UPDATE books SET {col} = ?2 WHERE id = ?1"),
                        params![id, v.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty())],
                    )?;
                }
                Ok(())
            };
            if let Some(t) = input
                .title
                .as_ref()
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
            {
                conn.execute("UPDATE books SET title = ?2 WHERE id = ?1", params![id, t])?;
            }
            set("author", &input.author)?;
            set("level", &input.level)?;
            set("genre", &input.genre)?;
            set("cover_media", &input.cover_media)?;
            set("objective", &input.objective)?;
            set("appreciation", &input.appreciation)?;
            if let Some(s) = &input.status {
                if !STATUSES.contains(&s.as_str()) {
                    return Err(Error::Invalid(format!("statut « {s} »")));
                }
                conn.execute("UPDATE books SET status = ?2 WHERE id = ?1", params![id, s])?;
            }
            if let Some(n) = input.chapters_total {
                conn.execute(
                    "UPDATE books SET chapters_total = ?2 WHERE id = ?1",
                    params![id, n],
                )?;
            }
            conn.execute(
                "UPDATE books SET updated_at = ?2 WHERE id = ?1",
                params![id, now()],
            )?;
        }
        self.get_book(id)
    }

    pub fn delete_book(&self, id: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE books SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn list_chapters(&self, book_id: &str) -> Result<Vec<Chapter>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT c.page_id, c.book_id, c.number, p.title, c.status, c.finished_at FROM chapters c JOIN pages p ON p.id = c.page_id
             WHERE c.book_id = ?1 AND p.deleted_at IS NULL ORDER BY c.number",
        )?;
        let rows = stmt.query_map([book_id], |r| {
            Ok(Chapter {
                page_id: r.get(0)?,
                book_id: r.get(1)?,
                number: r.get(2)?,
                title: r.get(3)?,
                status: r.get(4)?,
                finished_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn chapter_for_page(&self, page_id: &str) -> Result<Option<Chapter>> {
        let conn = self.conn();
        Ok(conn
            .query_row(
                "SELECT c.page_id, c.book_id, c.number, p.title, c.status, c.finished_at FROM chapters c JOIN pages p ON p.id = c.page_id WHERE c.page_id = ?1",
                [page_id],
                |r| Ok(Chapter { page_id: r.get(0)?, book_id: r.get(1)?, number: r.get(2)?, title: r.get(3)?, status: r.get(4)?, finished_at: r.get(5)? }),
            )
            .optional()?)
    }

    /// Ajoute un chapitre (numéro suivant par défaut), avec un contenu de départ.
    pub fn create_chapter(
        &self,
        book_id: &str,
        title: &str,
        number: Option<i64>,
        content: Option<serde_json::Value>,
        actor: &Actor,
    ) -> Result<Chapter> {
        self.get_book(book_id)?;
        let number = match number {
            Some(n) => n,
            None => self.conn().query_row(
                "SELECT COALESCE(MAX(number), 0) + 1 FROM chapters WHERE book_id = ?1",
                [book_id],
                |r| r.get(0),
            )?,
        };
        let content = content.unwrap_or_else(chapter_skeleton);
        let text = crate::pages::doc_text(&content);
        let page = self.create_page(
            NewPage {
                space: SPACE.into(),
                title: Some(title.trim().to_string()),
                content: Some(content),
                content_text: Some(text),
                ..Default::default()
            },
            actor,
        )?;
        self.conn().execute(
            "INSERT INTO chapters (page_id, book_id, number) VALUES (?1, ?2, ?3)",
            params![page.id, book_id, number],
        )?;
        self.conn().execute("UPDATE books SET status = CASE WHEN status = 'a_lire' THEN 'en_cours' ELSE status END, updated_at = ?2 WHERE id = ?1", params![book_id, now()])?;
        Ok(self.chapter_for_page(&page.id)?.expect("chapitre créé"))
    }

    pub fn set_chapter_status(&self, page_id: &str, status: &str) -> Result<()> {
        if !STATUSES.contains(&status) {
            return Err(Error::Invalid(format!("statut « {status} »")));
        }
        self.conn().execute(
            "UPDATE chapters SET status = ?2, finished_at = CASE WHEN ?2 = 'termine' THEN COALESCE(finished_at, ?3) ELSE NULL END WHERE page_id = ?1",
            params![page_id, status, chrono::Local::now().format("%Y-%m-%d").to_string()],
        )?;
        Ok(())
    }
}

/// Modèle d'un chapitre de lecture, avec les catégories de surligneur.
pub fn chapter_skeleton() -> serde_json::Value {
    use serde_json::json;
    let h = |l: u8, t: &str| json!({"type": "heading", "attrs": {"level": l}, "content": [{"type": "text", "text": t}]});
    let cell = |k: &str, t: &str| {
        json!({"type": k, "attrs": {"colspan": 1, "rowspan": 1, "colwidth": null}, "content": [
        if t.is_empty() { json!({"type": "paragraph"}) } else { json!({"type": "paragraph", "content": [{"type": "text", "text": t}]}) }]})
    };
    let table = |cols: &[&str]| {
        json!({"type": "table", "content": [
            {"type": "tableRow", "content": cols.iter().map(|c| cell("tableHeader", c)).collect::<Vec<_>>()},
            {"type": "tableRow", "content": cols.iter().map(|_| cell("tableCell", "")).collect::<Vec<_>>()},
        ]})
    };
    json!({"type": "doc", "content": [
        h(2, "Vocabulaire"), table(&["Mot", "Sens", "Usage"]),
        h(2, "Expressions"), table(&["Expression", "Sens", "Usage"]),
        h(2, "Mots et constructions à travailler avec des exemples"), table(&["Anglais", "Français"]),
        h(2, "Vocabulaire issu de mon bilan oral"), table(&["Mot", "Sens", "Usage"]),
        h(2, "My chapter summary"),
        h(3, "Ma version"), {"type": "paragraph"},
        h(3, "Version corrigée"), {"type": "paragraph"},
        h(2, "Corrections et feedback"), table(&["Formulation initiale", "Formulation naturelle"]),
        h(3, "Bilan de lecture"), {"type": "bulletList", "content": [{"type": "listItem", "content": [{"type": "paragraph"}]}]},
    ]})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn books_and_chapters() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let b = a
            .create_book(
                None,
                BookInput {
                    title: Some("The Hound of the Baskervilles".into()),
                    author: Some(Some("Arthur Conan Doyle".into())),
                    level: Some(Some("B1".into())),
                    chapters_total: Some(Some(15)),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(b.status, "a_lire");
        let c1 = a
            .create_chapter(&b.id, "Mr. Sherlock Holmes", None, None, &Actor::User)
            .unwrap();
        let c2 = a
            .create_chapter(
                &b.id,
                "The Curse of the Baskervilles",
                None,
                None,
                &Actor::User,
            )
            .unwrap();
        assert_eq!((c1.number, c2.number), (1, 2));
        a.set_chapter_status(&c1.page_id, "termine").unwrap();
        let b = a.get_book(&b.id).unwrap();
        assert_eq!(
            (b.status.as_str(), b.chapters_done, b.chapters_count),
            ("en_cours", 1, 2)
        );
        assert_eq!(
            a.current_book_title().unwrap().as_deref(),
            Some("The Hound of the Baskervilles")
        );
        assert!(!a
            .get_page(&c2.page_id)
            .unwrap()
            .content
            .to_string()
            .contains('—'));
        let cleared = a
            .update_book(
                &b.id,
                serde_json::from_str::<BookInput>(r#"{"author":null}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(cleared.author, None);
    }
}
