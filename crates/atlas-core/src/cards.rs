//! Flashcards : paquets, cartes, révision espacée, et création automatique
//! des cartes à partir des tableaux de vocabulaire d'un cours ou d'un chapitre.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::culture::norm;
use crate::pages::log;
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub id: String,
    pub subject_id: Option<String>,
    pub name: String,
    pub source_page_id: Option<String>,
    pub total: i64,
    pub due: i64,
    pub learned: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub deck_id: String,
    pub front: String,
    pub back: String,
    pub example: Option<String>,
    pub origin: String,
    pub reps: i64,
    pub interval: i64,
    pub due: Option<String>,
    pub last_review: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub deck_id: String,
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    pub total: u32,
}

/// Un couple extrait d'un tableau : terme, sens, et éventuel exemple.
#[derive(Debug, Clone, PartialEq)]
pub struct Extracted {
    pub front: String,
    pub back: String,
    pub example: Option<String>,
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

const CARD_COLS: &str =
    "id, deck_id, front, back, example, origin, reps, interval, due, last_review";

fn row_card(r: &rusqlite::Row) -> rusqlite::Result<Card> {
    Ok(Card {
        id: r.get(0)?,
        deck_id: r.get(1)?,
        front: r.get(2)?,
        back: r.get(3)?,
        example: r.get(4)?,
        origin: r.get(5)?,
        reps: r.get(6)?,
        interval: r.get(7)?,
        due: r.get(8)?,
        last_review: r.get(9)?,
    })
}

fn node_text(v: &serde_json::Value) -> String {
    let mut s = String::new();
    fn walk(v: &serde_json::Value, s: &mut String) {
        if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
            s.push_str(t);
        }
        if v.get("type").and_then(|t| t.as_str()) == Some("pageLink") {
            if let Some(l) = v
                .get("attrs")
                .and_then(|a| a.get("label"))
                .and_then(|l| l.as_str())
            {
                s.push_str(l);
            }
        }
        if let Some(c) = v.get("content").and_then(|c| c.as_array()) {
            for (i, x) in c.iter().enumerate() {
                if i > 0 && x.get("type").and_then(|t| t.as_str()) == Some("paragraph") {
                    s.push(' ');
                }
                walk(x, s);
            }
        }
    }
    walk(v, &mut s);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extrait le vocabulaire d'une page : les tableaux placés sous un titre qui
/// parle de vocabulaire, d'expressions ou de mots. Première colonne = terme,
/// deuxième = sens, troisième (facultative) = exemple ou usage.
pub fn extract_vocabulary(doc: &serde_json::Value) -> Vec<Extracted> {
    let mut out: Vec<Extracted> = vec![];
    // Niveau du titre qui a ouvert une section de vocabulaire : ses sous-titres
    // (ex. « As much », « Lie » sous « Mots et constructions ») en font partie.
    let mut wanted: Option<u64> = None;
    let Some(blocks) = doc.get("content").and_then(|c| c.as_array()) else {
        return out;
    };
    for b in blocks {
        match b.get("type").and_then(|t| t.as_str()) {
            Some("heading") => {
                let level = b
                    .pointer("/attrs/level")
                    .and_then(|l| l.as_u64())
                    .unwrap_or(1);
                let h = norm(&node_text(b));
                if [
                    "vocabulaire",
                    "expression",
                    "mots",
                    "vocabulary",
                    "words",
                    "constructions",
                ]
                .iter()
                .any(|k| h.contains(k))
                {
                    wanted = Some(level);
                } else if !matches!(wanted, Some(w) if level > w) {
                    wanted = None;
                }
            }
            Some("table") if wanted.is_some() => {
                let rows: Vec<&serde_json::Value> = b
                    .get("content")
                    .and_then(|c| c.as_array())
                    .map(|c| c.iter().collect())
                    .unwrap_or_default();
                // Rôle des colonnes d'après l'en-tête, s'il y en a un.
                let mut example_col: Option<usize> = None;
                let mut usage_col: Option<usize> = None;
                let mut has_header = false;
                if let Some(first) = rows.first() {
                    let cells: Vec<&serde_json::Value> = first
                        .get("content")
                        .and_then(|c| c.as_array())
                        .map(|c| c.iter().collect())
                        .unwrap_or_default();
                    let header_names: Vec<String> =
                        cells.iter().map(|c| norm(&node_text(c))).collect();
                    let is_header = cells
                        .iter()
                        .all(|c| c.get("type").and_then(|t| t.as_str()) == Some("tableHeader"))
                        || header_names.iter().any(|h| {
                            [
                                "mot",
                                "sens",
                                "anglais",
                                "francais",
                                "traduction",
                                "expression",
                                "usage",
                                "exemple",
                                "example",
                                "word",
                                "meaning",
                            ]
                            .contains(&h.as_str())
                        });
                    if is_header {
                        has_header = true;
                        for (i, h) in header_names.iter().enumerate().skip(2) {
                            if ["exemple", "example", "phrase", "contexte"]
                                .iter()
                                .any(|k| h.contains(k))
                                && example_col.is_none()
                            {
                                example_col = Some(i);
                            } else if ["usage", "registre"].iter().any(|k| h.contains(k))
                                && usage_col.is_none()
                            {
                                usage_col = Some(i);
                            }
                        }
                    }
                }
                if !has_header {
                    example_col = Some(2);
                }
                for row in rows.iter().skip(if has_header { 1 } else { 0 }) {
                    let cells: Vec<&serde_json::Value> = row
                        .get("content")
                        .and_then(|c| c.as_array())
                        .map(|c| c.iter().collect())
                        .unwrap_or_default();
                    let texts: Vec<String> = cells.iter().map(|c| node_text(c)).collect();
                    let front = texts.first().cloned().unwrap_or_default();
                    let mut back = texts.get(1).cloned().unwrap_or_default();
                    if front.is_empty()
                        || back.is_empty()
                        || out.iter().any(|e| norm(&e.front) == norm(&front))
                    {
                        continue;
                    }
                    if let Some(u) = usage_col
                        .and_then(|i| texts.get(i))
                        .filter(|u| !u.is_empty() && norm(u) != "courant")
                    {
                        back = format!("{back} ({})", u.to_lowercase());
                    }
                    let example = example_col
                        .and_then(|i| texts.get(i))
                        .cloned()
                        .filter(|s| !s.is_empty());
                    out.push(Extracted {
                        front,
                        back,
                        example,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

impl Atlas {
    pub fn list_decks(&self, subject_id: Option<&str>) -> Result<Vec<Deck>> {
        let t = today().format("%Y-%m-%d").to_string();
        let allowance = self.new_cards_allowance()?;
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT d.id, d.subject_id, d.name, d.source_page_id,
               (SELECT COUNT(*) FROM cards c WHERE c.deck_id = d.id AND c.deleted_at IS NULL),
               (SELECT COUNT(*) FROM cards c WHERE c.deck_id = d.id AND c.deleted_at IS NULL AND c.due <= ?2),
               (SELECT COUNT(*) FROM cards c WHERE c.deck_id = d.id AND c.deleted_at IS NULL AND c.reps >= 2),
               (SELECT COUNT(*) FROM cards c WHERE c.deck_id = d.id AND c.deleted_at IS NULL AND c.due IS NULL)
             FROM decks d WHERE d.deleted_at IS NULL AND (?1 IS NULL OR d.subject_id = ?1) ORDER BY d.created_at DESC",
        )?;
        let rows = stmt.query_map(params![subject_id, t], |r| {
            let reviews: i64 = r.get(5)?;
            let fresh: i64 = r.get(7)?;
            Ok(Deck {
                id: r.get(0)?,
                subject_id: r.get(1)?,
                name: r.get(2)?,
                source_page_id: r.get(3)?,
                total: r.get(4)?,
                due: reviews + fresh.min(allowance),
                learned: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_deck(
        &self,
        name: &str,
        subject_id: Option<String>,
        source_page_id: Option<String>,
    ) -> Result<Deck> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("nom du paquet".into()));
        }
        let id = new_id();
        self.conn().execute(
            "INSERT INTO decks (id, subject_id, name, source_page_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, subject_id, name, source_page_id, now()],
        )?;
        Ok(Deck {
            id,
            subject_id,
            name: name.into(),
            source_page_id,
            total: 0,
            due: 0,
            learned: 0,
        })
    }

    pub fn rename_deck(&self, id: &str, name: &str) -> Result<()> {
        if name.trim().is_empty() {
            return Err(Error::Invalid("nom du paquet".into()));
        }
        self.conn().execute(
            "UPDATE decks SET name = ?2 WHERE id = ?1",
            params![id, name.trim()],
        )?;
        Ok(())
    }

    pub fn delete_deck(&self, id: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE decks SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn deck_for_page(&self, page_id: &str) -> Result<Option<Deck>> {
        Ok(self
            .list_decks(None)?
            .into_iter()
            .find(|d| d.source_page_id.as_deref() == Some(page_id)))
    }

    pub fn deck_cards(&self, deck_id: &str) -> Result<Vec<Card>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("SELECT {CARD_COLS} FROM cards WHERE deck_id = ?1 AND deleted_at IS NULL ORDER BY created_at"))?;
        let rows = stmt.query_map([deck_id], row_card)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_flashcard(
        &self,
        deck_id: &str,
        front: &str,
        back: &str,
        example: Option<String>,
        actor: &Actor,
    ) -> Result<Card> {
        let (front, back) = (front.trim(), back.trim());
        if front.is_empty() || back.is_empty() {
            return Err(Error::Invalid(
                "une carte a besoin d’un recto et d’un verso".into(),
            ));
        }
        let id = new_id();
        let conn = self.conn();
        conn.execute(
            "INSERT INTO cards (id, deck_id, front, back, example, origin, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 'manual', ?6, ?7)",
            params![id, deck_id, front, back, example.filter(|e| !e.trim().is_empty()), actor.as_str(), now()],
        )?;
        log(&conn, actor, "card", &id, "create", None, None)?;
        Ok(conn.query_row(
            &format!("SELECT {CARD_COLS} FROM cards WHERE id = ?1"),
            [&id],
            row_card,
        )?)
    }

    pub fn edit_flashcard(
        &self,
        id: &str,
        front: &str,
        back: &str,
        example: Option<String>,
    ) -> Result<()> {
        if front.trim().is_empty() || back.trim().is_empty() {
            return Err(Error::Invalid(
                "une carte a besoin d’un recto et d’un verso".into(),
            ));
        }
        self.conn().execute(
            "UPDATE cards SET front = ?2, back = ?3, example = ?4 WHERE id = ?1",
            params![
                id,
                front.trim(),
                back.trim(),
                example.filter(|e| !e.trim().is_empty())
            ],
        )?;
        Ok(())
    }

    pub fn delete_flashcard(&self, id: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE cards SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    /// Cartes à réviser aujourd'hui (nouvelles comprises), d'un paquet ou de tous.
    /// Nouvelles cartes encore proposées aujourd'hui : on en découvre au plus
    /// `newCardsPerDay` (15 par défaut) par jour, pour que la pile reste légère.
    pub fn new_cards_allowance(&self) -> Result<i64> {
        let limit = self
            .setting("newCardsPerDay")?
            .and_then(|v| v.as_i64())
            .unwrap_or(15)
            .max(0);
        let t = today().format("%Y-%m-%d").to_string();
        let seen = self
            .setting("newCardsToday")?
            .filter(|v| v.get("date").and_then(|d| d.as_str()) == Some(t.as_str()))
            .and_then(|v| v.get("count").and_then(|c| c.as_i64()))
            .unwrap_or(0);
        Ok((limit - seen).max(0))
    }

    /// Cartes à revoir : toutes celles dont la date est passée, puis quelques
    /// nouvelles dans la limite du jour.
    pub fn due_cards(&self, deck_id: Option<&str>, limit: u32) -> Result<Vec<Card>> {
        let t = today().format("%Y-%m-%d").to_string();
        let allowance = self.new_cards_allowance()?;
        let conn = self.conn();
        let cols = CARD_COLS.replace(", ", ", c.");
        let mut out: Vec<Card> = {
            let mut stmt = conn.prepare(&format!(
                "SELECT c.{cols} FROM cards c JOIN decks d ON d.id = c.deck_id
                 WHERE c.deleted_at IS NULL AND d.deleted_at IS NULL AND (?1 IS NULL OR c.deck_id = ?1) AND c.due <= ?2
                 ORDER BY c.due, c.created_at LIMIT ?3"
            ))?;
            let rows = stmt.query_map(params![deck_id, t, limit], row_card)?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let room = (limit as i64 - out.len() as i64).min(allowance).max(0);
        let mut stmt = conn.prepare(&format!(
            "SELECT c.{cols} FROM cards c JOIN decks d ON d.id = c.deck_id
             WHERE c.deleted_at IS NULL AND d.deleted_at IS NULL AND (?1 IS NULL OR c.deck_id = ?1) AND c.due IS NULL
             ORDER BY c.created_at, c.rowid LIMIT ?2"
        ))?;
        let rows = stmt.query_map(params![deck_id, room], row_card)?;
        out.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        Ok(out)
    }

    pub fn due_count(&self) -> Result<i64> {
        let t = today().format("%Y-%m-%d").to_string();
        let allowance = self.new_cards_allowance()?;
        let (reviews, fresh): (i64, i64) = self.conn().query_row(
            "SELECT COALESCE(SUM(c.due <= ?1), 0), COALESCE(SUM(c.due IS NULL), 0) FROM cards c JOIN decks d ON d.id = c.deck_id WHERE c.deleted_at IS NULL AND d.deleted_at IS NULL",
            [t],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(reviews + fresh.min(allowance))
    }

    /// Révision espacée (inspirée de SM-2) : « Pas encore » fait revenir la
    /// carte demain ; « Je savais » espace de plus en plus (1, 3, puis × facilité).
    pub fn review_card(&self, id: &str, knew: bool) -> Result<Card> {
        let was_new: bool = self
            .conn()
            .query_row("SELECT due IS NULL FROM cards WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("carte {id}")))?;
        if was_new {
            let t = today().format("%Y-%m-%d").to_string();
            let seen = self
                .setting("newCardsToday")?
                .filter(|v| v.get("date").and_then(|d| d.as_str()) == Some(t.as_str()))
                .and_then(|v| v.get("count").and_then(|c| c.as_i64()))
                .unwrap_or(0);
            self.set_setting(
                "newCardsToday",
                &serde_json::json!({ "date": t, "count": seen + 1 }),
            )?;
        }
        let conn = self.conn();
        let (ease, interval, reps): (f64, i64, i64) = conn
            .query_row(
                "SELECT ease, interval, reps FROM cards WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("carte {id}")))?;
        let (ease, interval, reps, lapse) = if knew {
            let reps = reps + 1;
            let interval = match reps {
                1 => 1,
                2 => 3,
                _ => ((interval.max(1) as f64) * ease).round() as i64,
            };
            ((ease + 0.05).min(3.0), interval.min(365), reps, 0)
        } else {
            ((ease - 0.2).max(1.3), 1, 0, 1)
        };
        let due = (today() + chrono::Duration::days(interval))
            .format("%Y-%m-%d")
            .to_string();
        conn.execute(
            "UPDATE cards SET ease = ?2, interval = ?3, reps = ?4, lapses = lapses + ?5, due = ?6, last_review = ?7 WHERE id = ?1",
            params![id, ease, interval, reps, lapse, due, now()],
        )?;
        Ok(conn.query_row(
            &format!("SELECT {CARD_COLS} FROM cards WHERE id = ?1"),
            [id],
            row_card,
        )?)
    }

    /// Crée ou met à jour le paquet d'une page à partir de ses tableaux de
    /// vocabulaire. Les cartes ajoutées à la main et l'avancement des
    /// révisions sont conservés.
    pub fn sync_deck_from_page(
        &self,
        page_id: &str,
        subject_id: Option<String>,
    ) -> Result<SyncReport> {
        let page = self.get_page(page_id)?;
        let extracted = extract_vocabulary(&page.content);
        let deck = match self.deck_for_page(page_id)? {
            Some(d) => d,
            None => self.create_deck(
                if page.title.is_empty() {
                    "Paquet"
                } else {
                    &page.title
                },
                subject_id,
                Some(page_id.to_string()),
            )?,
        };
        let existing = self.deck_cards(&deck.id)?;
        let mut report = SyncReport {
            deck_id: deck.id.clone(),
            ..Default::default()
        };
        let conn = self.conn();
        for e in &extracted {
            match existing
                .iter()
                .find(|c| c.origin == "page" && norm(&c.front) == norm(&e.front))
            {
                Some(c) => {
                    if c.back != e.back || c.example != e.example {
                        conn.execute(
                            "UPDATE cards SET back = ?2, example = ?3 WHERE id = ?1",
                            params![c.id, e.back, e.example],
                        )?;
                        report.updated += 1;
                    }
                }
                None => {
                    conn.execute(
                        "INSERT INTO cards (id, deck_id, front, back, example, origin, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 'page', 'system', ?6)",
                        params![new_id(), deck.id, e.front, e.back, e.example, now()],
                    )?;
                    report.added += 1;
                }
            }
        }
        for c in existing.iter().filter(|c| {
            c.origin == "page" && !extracted.iter().any(|e| norm(&e.front) == norm(&c.front))
        }) {
            conn.execute(
                "UPDATE cards SET deleted_at = ?2 WHERE id = ?1",
                params![c.id, now()],
            )?;
            report.removed += 1;
        }
        conn.execute(
            "UPDATE decks SET name = ?2 WHERE id = ?1",
            params![
                deck.id,
                if page.title.is_empty() {
                    "Paquet".to_string()
                } else {
                    page.title.clone()
                }
            ],
        )?;
        drop(conn);
        report.total = self.deck_cards(&deck.id)?.len() as u32;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::{NewPage, PagePatch};
    use serde_json::json;

    fn table(rows: &[[&str; 3]]) -> serde_json::Value {
        let cell = |k: &str, t: &str| json!({"type": k, "content": [{"type": "paragraph", "content": [{"type": "text", "text": t}]}]});
        let mut out = vec![
            json!({"type": "tableRow", "content": [cell("tableHeader", "Mot"), cell("tableHeader", "Sens"), cell("tableHeader", "Usage")]}),
        ];
        for r in rows {
            out.push(json!({"type": "tableRow", "content": [cell("tableCell", r[0]), cell("tableCell", r[1]), cell("tableCell", r[2])]}));
        }
        json!({"type": "table", "content": out})
    }

    fn doc(vocab: &[[&str; 3]]) -> serde_json::Value {
        json!({"type": "doc", "content": [
            {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": "Vocabulaire"}]},
            table(vocab),
            {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": "Mots et constructions à travailler avec des exemples"}]},
            {"type": "heading", "attrs": {"level": 3}, "content": [{"type": "text", "text": "Yet"}]},
            table(&[["Not yet.", "Pas encore.", ""]]),
        ]})
    }

    #[test]
    fn extraction_and_sync_keep_progress() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let v = doc(&[
            ["Errand", "Course, commission", "Courant"],
            ["Fallacy", "Erreur de raisonnement", "Soutenu"],
        ]);
        let ex = extract_vocabulary(&v);
        assert_eq!(
            ex.len(),
            3,
            "les tableaux sous un titre de vocabulaire et ses sous-titres comptent"
        );
        assert_eq!(ex[0].example, None, "la colonne Usage n'est pas un exemple");
        assert_eq!(
            ex[0].back, "Course, commission",
            "« courant » n'est pas répété"
        );
        assert_eq!(ex[1].back, "Erreur de raisonnement (soutenu)");
        assert_eq!(ex[2].front, "Not yet.");

        let p = a
            .create_page(
                NewPage {
                    space: "lecture".into(),
                    title: Some("Chapitre 1".into()),
                    content: Some(v),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let r = a.sync_deck_from_page(&p.id, None).unwrap();
        assert_eq!((r.added, r.total), (3, 3));
        let cards = a.deck_cards(&r.deck_id).unwrap();
        a.review_card(&cards[0].id, true).unwrap();
        a.add_flashcard(&r.deck_id, "Keen", "Vif, enthousiaste", None, &Actor::User)
            .unwrap();

        let v2 = doc(&[
            ["Errand", "Course, commission, motif", "Courant"],
            ["Inference", "Déduction", "Soutenu"],
        ]);
        a.update_page(
            &p.id,
            PagePatch {
                content: Some(v2),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        let r2 = a.sync_deck_from_page(&p.id, None).unwrap();
        assert_eq!((r2.added, r2.updated, r2.removed, r2.total), (1, 1, 1, 4));
        let errand = a
            .deck_cards(&r.deck_id)
            .unwrap()
            .into_iter()
            .find(|c| c.front == "Errand")
            .unwrap();
        assert_eq!(errand.reps, 1, "l’avancement est conservé");
        assert!(
            a.deck_cards(&r.deck_id)
                .unwrap()
                .iter()
                .any(|c| c.front == "Keen"),
            "les cartes à la main restent"
        );
    }

    #[test]
    fn spaced_repetition() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let deck = a.create_deck("Test", None, None).unwrap();
        let c = a
            .add_flashcard(&deck.id, "since", "depuis", None, &Actor::User)
            .unwrap();
        assert_eq!(a.due_count().unwrap(), 1);
        let c1 = a.review_card(&c.id, true).unwrap();
        assert_eq!(c1.interval, 1);
        let c2 = a.review_card(&c.id, true).unwrap();
        assert_eq!(c2.interval, 3);
        let c3 = a.review_card(&c.id, true).unwrap();
        assert!(c3.interval >= 7);
        let c4 = a.review_card(&c.id, false).unwrap();
        assert_eq!((c4.interval, c4.reps), (1, 0));
        assert_eq!(a.due_count().unwrap(), 0, "revient demain");
        assert_eq!(a.list_decks(None).unwrap()[0].total, 1);
    }

    #[test]
    fn new_cards_are_capped_per_day() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let deck = a.create_deck("Test", None, None).unwrap();
        for i in 0..20 {
            a.add_flashcard(&deck.id, &format!("word {i}"), "mot", None, &Actor::User)
                .unwrap();
        }
        a.set_setting("newCardsPerDay", &serde_json::json!(5))
            .unwrap();
        assert_eq!(a.due_count().unwrap(), 5);
        let due = a.due_cards(None, 50).unwrap();
        assert_eq!(due.len(), 5);
        a.review_card(&due[0].id, true).unwrap();
        a.review_card(&due[1].id, false).unwrap();
        assert_eq!(
            a.due_count().unwrap(),
            3,
            "deux nouvelles découvertes, il en reste trois aujourd'hui"
        );
        assert_eq!(a.list_decks(None).unwrap()[0].due, 3);
    }
}
