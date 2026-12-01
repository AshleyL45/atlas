//! Carnet de culture : fiches (Panorama, Dossier, Focus), domaines, statuts,
//! fiches reliées et liens retour.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::pages::{log, NewPage, PageSummary};
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

pub const FORMATS: &[&str] = &["panorama", "dossier", "focus"];
pub const SPACE: &str = "culture";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Domain {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub sort_key: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: String,
    pub name: String,
    /// neutral | accent | good | warm
    pub tone: String,
    pub done: bool,
    pub sort_key: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CultureCard {
    pub page_id: String,
    pub title: String,
    pub cover_media: Option<String>,
    pub excerpt: String,
    pub domain_id: Option<String>,
    pub format: String,
    pub status_id: Option<String>,
    pub date: Option<String>,
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
    pub period_label: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCard {
    pub title: String,
    pub domain_id: Option<String>,
    pub format: Option<String>,
    pub status_id: Option<String>,
    pub date: Option<String>,
    pub content: Option<serde_json::Value>,
    pub content_text: Option<String>,
    /// Partir du squelette de fiche (si aucun contenu n'est fourni).
    #[serde(default)]
    pub template: bool,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardPatch {
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub domain_id: Option<Option<String>>,
    pub format: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub status_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub date: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub period_start: Option<Option<i64>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub period_end: Option<Option<i64>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub period_label: Option<Option<String>>,
}

const DEFAULT_DOMAINS: &[&str] = &[
    "Histoire",
    "Philosophie",
    "Sciences",
    "Arts",
    "Littérature",
    "Société",
    "Psychologie",
    "Religion et théologie",
    "Mythologie",
    "Langues et linguistique",
    "Faune et flore",
    "Politique",
    "Autre",
];
const DEFAULT_STATUSES: &[(&str, &str, bool)] = &[
    ("À explorer", "neutral", false),
    ("En cours", "accent", false),
    ("Terminé", "good", true),
];

const CARD_SELECT: &str = "SELECT p.id, p.title, p.cover_media, p.content_text, c.domain_id, c.format, c.status_id, c.date,
        c.period_start, c.period_end, c.period_label, p.created_at, p.updated_at
     FROM culture_cards c JOIN pages p ON p.id = c.page_id";

fn row_card(r: &rusqlite::Row) -> rusqlite::Result<CultureCard> {
    let text: String = r.get(3)?;
    let excerpt: String = text
        .split_whitespace()
        .take(40)
        .collect::<Vec<_>>()
        .join(" ");
    Ok(CultureCard {
        page_id: r.get(0)?,
        title: r.get(1)?,
        cover_media: r.get(2)?,
        excerpt,
        domain_id: r.get(4)?,
        format: r.get(5)?,
        status_id: r.get(6)?,
        date: r.get(7)?,
        period_start: r.get(8)?,
        period_end: r.get(9)?,
        period_label: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
    })
}

fn check_format(f: &str) -> Result<()> {
    if FORMATS.contains(&f) {
        Ok(())
    } else {
        Err(Error::Invalid(format!("format « {f} »")))
    }
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 {
        Err(Error::Invalid("nom".into()))
    } else {
        Ok(n.to_string())
    }
}

/// Normalisation pour comparer des noms (sans accents ni majuscules).
pub fn norm(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            'æ' => 'a',
            '’' | '\'' => ' ',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Atlas {
    /// Domaines et statuts par défaut, créés une seule fois.
    pub fn seed_culture_defaults(&self) -> Result<()> {
        if self.setting("cultureSeeded")?.is_some() {
            return Ok(());
        }
        {
            let conn = self.conn();
            let n: i64 = conn.query_row("SELECT COUNT(*) FROM domains", [], |r| r.get(0))?;
            if n == 0 {
                for (i, name) in DEFAULT_DOMAINS.iter().enumerate() {
                    conn.execute(
                        "INSERT INTO domains (id, name, sort_key, created_at) VALUES (?1, ?2, ?3, ?4)",
                        params![new_id(), name, i as f64, now()],
                    )?;
                }
            }
            let n: i64 = conn.query_row("SELECT COUNT(*) FROM statuses", [], |r| r.get(0))?;
            if n == 0 {
                for (i, (name, tone, done)) in DEFAULT_STATUSES.iter().enumerate() {
                    conn.execute(
                        "INSERT INTO statuses (id, name, tone, done, sort_key) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![new_id(), name, tone, done, i as f64],
                    )?;
                }
            }
        }
        self.set_setting("cultureSeeded", &serde_json::Value::Bool(true))
    }

    // ------------------------------------------------------------ Domaines

    pub fn list_domains(&self) -> Result<Vec<Domain>> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT id, name, parent_id, sort_key FROM domains ORDER BY sort_key, name")?;
        let rows = stmt.query_map([], |r| {
            Ok(Domain {
                id: r.get(0)?,
                name: r.get(1)?,
                parent_id: r.get(2)?,
                sort_key: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_domain(&self, name: &str, parent_id: Option<String>) -> Result<Domain> {
        let name = clean_name(name)?;
        if let Some(existing) = self
            .list_domains()?
            .into_iter()
            .find(|d| norm(&d.name) == norm(&name) && d.parent_id == parent_id)
        {
            return Ok(existing);
        }
        let conn = self.conn();
        if let Some(p) = &parent_id {
            let ok: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM domains WHERE id = ?1 AND parent_id IS NULL)",
                [p],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(Error::Invalid(
                    "un sous-domaine doit dépendre d’un domaine".into(),
                ));
            }
        }
        let max: f64 =
            conn.query_row("SELECT COALESCE(MAX(sort_key), 0) FROM domains", [], |r| {
                r.get(0)
            })?;
        let id = new_id();
        conn.execute(
            "INSERT INTO domains (id, name, parent_id, sort_key, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, parent_id, max + 1.0, now()],
        )?;
        Ok(Domain {
            id,
            name,
            parent_id,
            sort_key: max + 1.0,
        })
    }

    pub fn rename_domain(&self, id: &str, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.conn().execute(
            "UPDATE domains SET name = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    /// Supprime un domaine : ses fiches et sous-domaines remontent au parent (ou à « aucun »).
    pub fn delete_domain(&self, id: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let parent: Option<String> = tx
            .query_row("SELECT parent_id FROM domains WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("domaine {id}")))?;
        tx.execute(
            "UPDATE culture_cards SET domain_id = ?2 WHERE domain_id = ?1",
            params![id, parent],
        )?;
        tx.execute(
            "UPDATE domains SET parent_id = NULL WHERE parent_id = ?1",
            [id],
        )?;
        tx.execute("DELETE FROM domains WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------ Statuts

    pub fn list_statuses(&self) -> Result<Vec<Status>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT id, name, tone, done, sort_key FROM statuses ORDER BY sort_key")?;
        let rows = stmt.query_map([], |r| {
            Ok(Status {
                id: r.get(0)?,
                name: r.get(1)?,
                tone: r.get(2)?,
                done: r.get(3)?,
                sort_key: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_status(&self, name: &str, tone: &str) -> Result<Status> {
        let name = clean_name(name)?;
        let conn = self.conn();
        let max: f64 =
            conn.query_row("SELECT COALESCE(MAX(sort_key), 0) FROM statuses", [], |r| {
                r.get(0)
            })?;
        let id = new_id();
        conn.execute(
            "INSERT INTO statuses (id, name, tone, done, sort_key) VALUES (?1, ?2, ?3, 0, ?4)",
            params![id, name, tone, max + 1.0],
        )?;
        Ok(Status {
            id,
            name,
            tone: tone.into(),
            done: false,
            sort_key: max + 1.0,
        })
    }

    pub fn update_status(&self, id: &str, name: &str, tone: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.conn().execute(
            "UPDATE statuses SET name = ?2, tone = ?3 WHERE id = ?1",
            params![id, name, tone],
        )?;
        Ok(())
    }

    pub fn delete_status(&self, id: &str) -> Result<()> {
        let conn = self.conn();
        conn.execute(
            "UPDATE culture_cards SET status_id = NULL WHERE status_id = ?1",
            [id],
        )?;
        conn.execute("DELETE FROM statuses WHERE id = ?1", [id])?;
        Ok(())
    }

    // ------------------------------------------------------------ Fiches

    pub fn create_card(&self, new: NewCard, actor: &Actor) -> Result<CultureCard> {
        let format = new.format.unwrap_or_else(|| "focus".into());
        check_format(&format)?;
        let status = match new.status_id {
            Some(s) => Some(s),
            None => self.list_statuses()?.into_iter().next().map(|s| s.id),
        };
        let (content, content_text) = match (new.content, new.template) {
            (Some(c), _) => {
                let t = new
                    .content_text
                    .unwrap_or_else(|| crate::pages::doc_text(&c));
                (Some(c), Some(t))
            }
            (None, true) => {
                let c = card_skeleton();
                let t = crate::pages::doc_text(&c);
                (Some(c), Some(t))
            }
            (None, false) => (None, new.content_text),
        };
        let page = self.create_page(
            NewPage {
                space: SPACE.into(),
                title: Some(new.title.trim().to_string()),
                content,
                content_text,
                ..Default::default()
            },
            actor,
        )?;
        let date = new
            .date
            .or_else(|| Some(chrono::Local::now().format("%Y-%m-%d").to_string()));
        {
            let conn = self.conn();
            conn.execute(
                "INSERT INTO culture_cards (page_id, domain_id, format, status_id, date) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![page.id, new.domain_id, format, status, date],
            )?;
        }
        self.get_card(&page.id)
    }

    pub fn get_card(&self, page_id: &str) -> Result<CultureCard> {
        let conn = self.conn();
        conn.query_row(
            &format!("{CARD_SELECT} WHERE c.page_id = ?1"),
            [page_id],
            row_card,
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("fiche {page_id}")))
    }

    pub fn list_cards(&self) -> Result<Vec<CultureCard>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "{CARD_SELECT} WHERE p.deleted_at IS NULL ORDER BY p.updated_at DESC"
        ))?;
        let rows = stmt.query_map([], row_card)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn update_card(
        &self,
        page_id: &str,
        patch: CardPatch,
        actor: &Actor,
    ) -> Result<CultureCard> {
        let before = self.get_card(page_id)?;
        {
            let conn = self.conn();
            if let Some(d) = &patch.domain_id {
                conn.execute(
                    "UPDATE culture_cards SET domain_id = ?2 WHERE page_id = ?1",
                    params![page_id, d],
                )?;
            }
            if let Some(f) = &patch.format {
                check_format(f)?;
                conn.execute(
                    "UPDATE culture_cards SET format = ?2 WHERE page_id = ?1",
                    params![page_id, f],
                )?;
            }
            if let Some(s) = &patch.status_id {
                conn.execute(
                    "UPDATE culture_cards SET status_id = ?2 WHERE page_id = ?1",
                    params![page_id, s],
                )?;
            }
            if let Some(d) = &patch.date {
                conn.execute(
                    "UPDATE culture_cards SET date = ?2 WHERE page_id = ?1",
                    params![page_id, d],
                )?;
            }
            if let Some(v) = &patch.period_start {
                conn.execute(
                    "UPDATE culture_cards SET period_start = ?2 WHERE page_id = ?1",
                    params![page_id, v],
                )?;
            }
            if let Some(v) = &patch.period_end {
                conn.execute(
                    "UPDATE culture_cards SET period_end = ?2 WHERE page_id = ?1",
                    params![page_id, v],
                )?;
            }
            if let Some(v) = &patch.period_label {
                conn.execute(
                    "UPDATE culture_cards SET period_label = ?2 WHERE page_id = ?1",
                    params![page_id, v],
                )?;
            }
            conn.execute(
                "UPDATE pages SET updated_at = ?2 WHERE id = ?1",
                params![page_id, now()],
            )?;
        }
        let after = self.get_card(page_id)?;
        log(
            &self.conn(),
            actor,
            "culture_card",
            page_id,
            "update",
            Some(&serde_json::to_value(&before)?),
            Some(&serde_json::to_value(&after)?),
        )?;
        Ok(after)
    }

    /// Duplique une page (et ses propriétés de fiche, le cas échéant).
    /// Sert notamment à partir du « Modèle de fiche » pour un nouveau sujet.
    pub fn duplicate_page(&self, id: &str, actor: &Actor) -> Result<String> {
        let src = self.get_page(id)?;
        let text = crate::pages::doc_text(&src.content);
        let title = if src.title.ends_with("(à dupliquer)") {
            "Nouvelle fiche".to_string()
        } else if src.title.trim().is_empty() {
            "Sans titre (copie)".to_string()
        } else {
            format!("{} (copie)", src.title.trim())
        };
        let page = self.create_page(
            NewPage {
                space: src.space.clone(),
                parent_id: src.parent_id.clone(),
                title: Some(title),
                icon: src.icon.clone(),
                content: Some(src.content.clone()),
                content_text: Some(text),
            },
            actor,
        )?;
        let conn = self.conn();
        conn.execute(
            "UPDATE pages SET cover_media = ?2 WHERE id = ?1",
            params![page.id, src.cover_media],
        )?;
        let card: Option<(Option<String>, String, Option<String>, Option<i64>, Option<i64>, Option<String>)> = conn
            .query_row(
                "SELECT domain_id, format, status_id, period_start, period_end, period_label FROM culture_cards WHERE page_id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;
        if let Some((domain, format, status, ps, pe, pl)) = card {
            let first_status: Option<String> = conn
                .query_row(
                    "SELECT id FROM statuses ORDER BY sort_key LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            conn.execute(
                "INSERT INTO culture_cards (page_id, domain_id, format, status_id, date, period_start, period_end, period_label) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![page.id, domain, format, first_status.or(status), chrono::Local::now().format("%Y-%m-%d").to_string(), ps, pe, pl],
            )?;
        }
        Ok(page.id)
    }

    /// Crée une fois la fiche « Modèle de fiche (à dupliquer) ».
    pub fn seed_template_card(&self) -> Result<()> {
        if self.setting("templateCardSeeded")?.is_some() {
            return Ok(());
        }
        self.create_card(
            NewCard {
                title: "Modèle de fiche (à dupliquer)".into(),
                format: Some("dossier".into()),
                template: true,
                ..Default::default()
            },
            &Actor::System,
        )?;
        self.set_setting("templateCardSeeded", &serde_json::Value::Bool(true))
    }

    // ------------------------------------------------------------ Relations et liens

    pub fn relate_pages(&self, a: &str, b: &str) -> Result<()> {
        if a == b {
            return Err(Error::Invalid(
                "une page ne peut pas être reliée à elle-même".into(),
            ));
        }
        let (x, y) = if a < b { (a, b) } else { (b, a) };
        self.conn().execute(
            "INSERT OR IGNORE INTO page_relations (a, b, created_at) VALUES (?1, ?2, ?3)",
            params![x, y, now()],
        )?;
        Ok(())
    }

    pub fn unrelate_pages(&self, a: &str, b: &str) -> Result<()> {
        let (x, y) = if a < b { (a, b) } else { (b, a) };
        self.conn().execute(
            "DELETE FROM page_relations WHERE a = ?1 AND b = ?2",
            params![x, y],
        )?;
        Ok(())
    }

    fn summaries(&self, sql: &str, id: &str) -> Result<Vec<PageSummary>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([id], |r| {
            let text: String = r.get(5)?;
            Ok(PageSummary {
                id: r.get(0)?,
                space: r.get(1)?,
                title: r.get(2)?,
                icon: r.get(3)?,
                cover_media: r.get(4)?,
                excerpt: text.chars().take(140).collect(),
                updated_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Fiches reliées explicitement à une page.
    pub fn related_pages(&self, id: &str) -> Result<Vec<PageSummary>> {
        self.summaries(
            "SELECT p.id, p.space, p.title, p.icon, p.cover_media, p.content_text, p.updated_at FROM page_relations r
             JOIN pages p ON p.id = CASE WHEN r.a = ?1 THEN r.b ELSE r.a END
             WHERE (r.a = ?1 OR r.b = ?1) AND p.deleted_at IS NULL ORDER BY p.title",
            id,
        )
    }

    /// Pages qui mentionnent celle-ci dans leur texte (liens retour).
    pub fn backlinks(&self, id: &str) -> Result<Vec<PageSummary>> {
        self.summaries(
            "SELECT p.id, p.space, p.title, p.icon, p.cover_media, p.content_text, p.updated_at FROM page_links l
             JOIN pages p ON p.id = l.source_id WHERE l.target_id = ?1 AND p.deleted_at IS NULL ORDER BY p.updated_at DESC",
            id,
        )
    }

    /// Recherche par titre, pour relier ou mentionner une page.
    pub fn find_pages_by_title(&self, query: &str, limit: u32) -> Result<Vec<PageSummary>> {
        let terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .take(8)
            .map(|w| format!("title:\"{}\"*", w.replace('"', "")))
            .collect();
        let conn = self.conn();
        let (sql, q) = if terms.is_empty() {
            (
                "SELECT id, space, title, icon, cover_media, content_text, updated_at FROM pages
                 WHERE deleted_at IS NULL AND space != 'journal' AND ?1 = ?1 ORDER BY updated_at DESC LIMIT ?2"
                    .to_string(),
                String::new(),
            )
        } else {
            (
                "SELECT p.id, p.space, p.title, p.icon, p.cover_media, p.content_text, p.updated_at
                 FROM pages_fts JOIN pages p ON p.rowid = pages_fts.rowid
                 WHERE pages_fts MATCH ?1 AND p.deleted_at IS NULL AND p.space != 'journal'
                 ORDER BY bm25(pages_fts) LIMIT ?2"
                    .to_string(),
                terms.join(" "),
            )
        };
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![q, limit], |r| {
            let text: String = r.get(5)?;
            Ok(PageSummary {
                id: r.get(0)?,
                space: r.get(1)?,
                title: r.get(2)?,
                icon: r.get(3)?,
                cover_media: r.get(4)?,
                excerpt: text.chars().take(100).collect(),
                updated_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Squelette d'une fiche du carnet : des sections à développer ou supprimer.
pub fn card_skeleton() -> serde_json::Value {
    use serde_json::{json, Value};
    let h = |level: u8, t: &str| json!({"type": "heading", "attrs": {"level": level}, "content": [{"type": "text", "text": t}]});
    let hint = |t: &str| json!({"type": "paragraph", "content": [{"type": "text", "marks": [{"type": "italic"}], "text": t}]});
    let p = || json!({"type": "paragraph"});
    let bullets = |items: &[&str]| {
        json!({"type": "bulletList", "content": items.iter().map(|t| json!({"type": "listItem", "content": [
        if t.is_empty() { json!({"type": "paragraph"}) } else { json!({"type": "paragraph", "content": [{"type": "text", "text": t}]}) }]})).collect::<Vec<Value>>()})
    };
    let ordered = |items: &[&str]| json!({"type": "orderedList", "attrs": {"start": 1}, "content": items.iter().map(|t| json!({"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": t}]}]})).collect::<Vec<Value>>()});
    let callout = |variant: &str, title: &str| {
        json!({"type": "callout", "attrs": {"variant": variant}, "content": [
        {"type": "paragraph", "content": [{"type": "text", "marks": [{"type": "bold"}], "text": title}]}, {"type": "paragraph"}]})
    };
    let cell = |kind: &str, t: &str| {
        json!({"type": kind, "attrs": {"colspan": 1, "rowspan": 1, "colwidth": null}, "content": [
        if t.is_empty() { json!({"type": "paragraph"}) } else { json!({"type": "paragraph", "content": [{"type": "text", "text": t}]}) }]})
    };
    let row = |kind: &str, cells: &[&str]| json!({"type": "tableRow", "content": cells.iter().map(|c| cell(kind, c)).collect::<Vec<Value>>()});
    json!({"type": "doc", "content": [
        h(2, "Introduction"),
        hint("De quoi parle-t-on ? Pourquoi ce sujet m’intéresse, et ce que je cherche à comprendre."),
        h(2, "Plan"),
        ordered(&["Première partie", "Deuxième partie", "Troisième partie"]),
        h(2, "Développement"),
        h(3, "1. Première partie"), p(),
        h(3, "2. Deuxième partie"), p(),
        h(3, "3. Troisième partie"), p(),
        h(2, "Repères essentiels"),
        {"type": "table", "content": [
            row("tableHeader", &["Date", "Événement ou personnage", "Pourquoi c’est important"]),
            row("tableCell", &["", "", ""]),
            row("tableCell", &["", "", ""]),
        ]},
        h(2, "Notions et vocabulaire"),
        bullets(&[""]),
        h(2, "Débats et interprétations"),
        hint("Les différents points de vue, les controverses, ce qui fait encore discuter."),
        callout("info", "Ce que je retiens"),
        callout("note", "Mes réflexions personnelles"),
        h(2, "Questions à approfondir"),
        {"type": "taskList", "content": [{"type": "taskItem", "attrs": {"checked": false}, "content": [{"type": "paragraph"}]}]},
        h(2, "Bibliographie et ressources"),
        h(3, "Livres"), bullets(&[""]),
        h(3, "Articles et sites"), bullets(&[""]),
        h(3, "Vidéos et podcasts"), bullets(&[""]),
        h(2, "Fiches liées"),
        hint("Tapez [[ pour lier une autre fiche du carnet."),
    ]})
}

/// Identifiants des pages mentionnées dans un document (nœuds « pageLink »).
pub fn extract_links(doc: &serde_json::Value) -> Vec<String> {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        if v.get("type").and_then(|t| t.as_str()) == Some("pageLink") {
            if let Some(id) = v
                .get("attrs")
                .and_then(|a| a.get("id"))
                .and_then(|i| i.as_str())
            {
                if !out.iter().any(|x| x == id) {
                    out.push(id.to_string());
                }
            }
        }
        if let Some(children) = v.get("content").and_then(|c| c.as_array()) {
            for c in children {
                walk(c, out);
            }
        }
    }
    let mut out = vec![];
    walk(doc, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::PagePatch;

    fn atlas() -> (tempfile::TempDir, Atlas) {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.seed_culture_defaults().unwrap();
        (d, a)
    }

    #[test]
    fn cards_domains_statuses() {
        let (_d, a) = atlas();
        assert_eq!(a.list_statuses().unwrap().len(), 3);
        let hist = a
            .list_domains()
            .unwrap()
            .into_iter()
            .find(|d| d.name == "Histoire")
            .unwrap();
        let egypte = a
            .create_domain("Égypte ancienne", Some(hist.id.clone()))
            .unwrap();
        assert_eq!(
            a.create_domain("egypte ancienne", Some(hist.id.clone()))
                .unwrap()
                .id,
            egypte.id,
            "pas de doublon"
        );
        let c = a
            .create_card(
                NewCard {
                    title: "Hatchepsout".into(),
                    domain_id: Some(egypte.id.clone()),
                    format: Some("focus".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        assert_eq!(
            c.status_id,
            Some(a.list_statuses().unwrap()[0].id.clone()),
            "statut par défaut : À explorer"
        );
        assert!(a
            .create_card(
                NewCard {
                    title: "x".into(),
                    format: Some("roman".into()),
                    ..Default::default()
                },
                &Actor::User
            )
            .is_err());
        let c = a
            .update_card(
                &c.page_id,
                CardPatch {
                    period_start: Some(Some(-1479)),
                    period_end: Some(Some(-1458)),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        assert_eq!(c.period_start, Some(-1479));
        // Supprimer un sous-domaine renvoie ses fiches au domaine parent.
        a.delete_domain(&egypte.id).unwrap();
        assert_eq!(a.get_card(&c.page_id).unwrap().domain_id, Some(hist.id));
        assert_eq!(a.list_cards().unwrap().len(), 1);
    }

    #[test]
    fn relations_links_backlinks() {
        let (_d, a) = atlas();
        let pano = a
            .create_card(
                NewCard {
                    title: "Comprendre l’Égypte ancienne".into(),
                    format: Some("panorama".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let focus = a
            .create_card(
                NewCard {
                    title: "Hatchepsout".into(),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        a.relate_pages(&focus.page_id, &pano.page_id).unwrap();
        a.relate_pages(&pano.page_id, &focus.page_id).unwrap();
        assert_eq!(a.related_pages(&pano.page_id).unwrap().len(), 1);
        assert_eq!(a.related_pages(&focus.page_id).unwrap()[0].id, pano.page_id);
        assert!(a.relate_pages(&pano.page_id, &pano.page_id).is_err());

        let doc = serde_json::json!({"type":"doc","content":[{"type":"paragraph","content":[
            {"type":"text","text":"Voir "},{"type":"pageLink","attrs":{"id": focus.page_id, "label":"Hatchepsout"}}]}]});
        a.update_page(
            &pano.page_id,
            PagePatch {
                content: Some(doc),
                content_text: Some("Voir Hatchepsout".into()),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        let back = a.backlinks(&focus.page_id).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].id, pano.page_id);
        // Le lien disparaît du texte → plus de lien retour.
        let empty = serde_json::json!({"type":"doc","content":[]});
        a.update_page(
            &pano.page_id,
            PagePatch {
                content: Some(empty),
                content_text: Some(String::new()),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        assert!(a.backlinks(&focus.page_id).unwrap().is_empty());

        assert_eq!(a.find_pages_by_title("hatch", 5).unwrap().len(), 1);
        assert_eq!(
            a.find_pages_by_title("egypte", 5).unwrap()[0].id,
            pano.page_id
        );
    }

    #[test]
    fn template_and_duplicate() {
        let (_d, a) = atlas();
        a.seed_template_card().unwrap();
        a.seed_template_card().unwrap();
        let cards = a.list_cards().unwrap();
        assert_eq!(cards.len(), 1);
        let model = &cards[0];
        assert!(a
            .get_page(&model.page_id)
            .unwrap()
            .content
            .to_string()
            .contains("Bibliographie et ressources"));
        let copy = a.duplicate_page(&model.page_id, &Actor::User).unwrap();
        let c = a.get_card(&copy).unwrap();
        assert_eq!(c.title, "Nouvelle fiche");
        assert_eq!(c.format, "dossier");
        assert!(a.search_pages("bibliographie", 10).unwrap().len() >= 2);
        assert!(
            !card_skeleton().to_string().contains('—'),
            "pas de tiret cadratin"
        );
    }

    #[test]
    fn normalization() {
        assert_eq!(norm("  Égypte  Ancienne "), "egypte ancienne");
        assert_eq!(norm("L’Œuvre"), "l oeuvre".replace("oe", "o"));
    }
}
