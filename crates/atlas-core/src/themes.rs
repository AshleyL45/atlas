//! Banque de thèmes : les idées de sujets à explorer un jour, par catégorie.
//! « Explorer ce sujet » les transforme en fiche du carnet de culture.

use rand_free::pick;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::culture::{norm, NewCard, FORMATS};
use crate::pages::log;
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeCategory {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
    pub sort_key: f64,
    /// Nombre d'idées (explorées comprises).
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: String,
    pub title: String,
    pub category_id: Option<String>,
    pub format: Option<String>,
    pub description: Option<String>,
    pub notes: Option<String>,
    /// Fiche créée à partir de cette idée.
    pub page_id: Option<String>,
    pub explored_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePatch {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub category_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub format: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub notes: Option<Option<String>>,
}

/// La banque de thèmes reprise de Notion, intégrée à l'application.
pub const NOTION_BANK: &str = include_str!("../data/banque_themes.md");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreOptions {
    pub domain_id: Option<String>,
    pub format: Option<String>,
    #[serde(default)]
    pub template: bool,
    /// Contenu de départ (modèle de fiche), préparé par l'interface.
    pub content: Option<serde_json::Value>,
    pub content_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub categories_found: u32,
    pub categories_created: u32,
    pub themes_found: u32,
    pub themes_created: u32,
    pub duplicates: u32,
    /// Lignes de liste qui n'ont pas pu être interprétées.
    pub skipped: Vec<String>,
    /// Le fichier ressemble bien à une banque de thèmes (la plupart des
    /// idées ont un format Panorama, Dossier ou Focus).
    pub looks_like_bank: bool,
}

/// Une idée lue dans un export Notion.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedTheme {
    pub category: Option<(Option<String>, String)>,
    pub format: Option<String>,
    pub title: String,
}

const COLS: &str =
    "id, title, category_id, format, description, notes, page_id, explored_at, created_at";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Theme> {
    Ok(Theme {
        id: r.get(0)?,
        title: r.get(1)?,
        category_id: r.get(2)?,
        format: r.get(3)?,
        description: r.get(4)?,
        notes: r.get(5)?,
        page_id: r.get(6)?,
        explored_at: r.get(7)?,
        created_at: r.get(8)?,
    })
}

fn check_format(f: &Option<String>) -> Result<()> {
    match f {
        Some(x) if !FORMATS.contains(&x.as_str()) => Err(Error::Invalid(format!("format « {x} »"))),
        _ => Ok(()),
    }
}

/// Sépare un éventuel emoji en tête d'un titre de catégorie (« 🏺 Égypte ancienne »).
fn split_emoji(s: &str) -> (Option<String>, String) {
    let s = s.trim();
    let mut parts = s.splitn(2, char::is_whitespace);
    let first = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("").trim();
    if !rest.is_empty() && !first.chars().any(|c| c.is_alphanumeric()) {
        (Some(first.to_string()), rest.to_string())
    } else {
        (None, s.to_string())
    }
}

/// Lit le Markdown d'une banque de thèmes exportée de Notion :
/// « ## 🏺 Catégorie » puis « - **Focus** — Titre ».
pub fn parse_theme_bank(md: &str) -> (Vec<ParsedTheme>, Vec<String>) {
    let mut out = vec![];
    let mut skipped = vec![];
    let mut category: Option<(Option<String>, String)> = None;
    let mut in_aside = false;
    for raw in md.lines() {
        let line = raw.trim();
        if line.starts_with("<aside") {
            in_aside = true;
            continue;
        }
        if line.starts_with("</aside") {
            in_aside = false;
            continue;
        }
        if in_aside {
            continue;
        }
        if let Some(h) = line.strip_prefix("## ") {
            category = Some(split_emoji(h));
            continue;
        }
        let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) else {
            continue;
        };
        if category.is_none() {
            continue;
        }
        let item = item.trim();
        let (format, title) = match item.strip_prefix("**").and_then(|r| r.split_once("**")) {
            Some((fmt, rest)) => {
                let f = norm(fmt);
                let rest = rest
                    .trim_start()
                    .trim_start_matches(['—', '–', '-', ':'])
                    .trim();
                if FORMATS.contains(&f.as_str()) {
                    (Some(f), rest.to_string())
                } else {
                    (None, item.replace("**", "").trim().to_string())
                }
            }
            None => (None, item.to_string()),
        };
        let title = title.replace("**", "").trim().to_string();
        if title.is_empty() {
            skipped.push(raw.to_string());
            continue;
        }
        out.push(ParsedTheme {
            category: category.clone(),
            format,
            title,
        });
    }
    (out, skipped)
}

impl Atlas {
    pub fn theme_categories(&self) -> Result<Vec<ThemeCategory>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.name, c.emoji, c.sort_key,
                    (SELECT COUNT(*) FROM themes t WHERE t.category_id = c.id AND t.deleted_at IS NULL)
             FROM theme_categories c ORDER BY c.sort_key, c.name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ThemeCategory {
                id: r.get(0)?,
                name: r.get(1)?,
                emoji: r.get(2)?,
                sort_key: r.get(3)?,
                count: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_theme_category(
        &self,
        name: &str,
        emoji: Option<String>,
    ) -> Result<ThemeCategory> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("nom de catégorie".into()));
        }
        if let Some(c) = self
            .theme_categories()?
            .into_iter()
            .find(|c| norm(&c.name) == norm(name))
        {
            return Ok(c);
        }
        let conn = self.conn();
        let max: f64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_key), 0) FROM theme_categories",
            [],
            |r| r.get(0),
        )?;
        let id = new_id();
        conn.execute(
            "INSERT INTO theme_categories (id, name, emoji, sort_key, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, emoji, max + 1.0, now()],
        )?;
        Ok(ThemeCategory {
            id,
            name: name.into(),
            emoji,
            sort_key: max + 1.0,
            count: 0,
        })
    }

    pub fn update_theme_category(&self, id: &str, name: &str, emoji: Option<String>) -> Result<()> {
        if name.trim().is_empty() {
            return Err(Error::Invalid("nom de catégorie".into()));
        }
        self.conn().execute(
            "UPDATE theme_categories SET name = ?2, emoji = ?3 WHERE id = ?1",
            params![id, name.trim(), emoji],
        )?;
        Ok(())
    }

    /// Supprime une catégorie ; ses idées sont conservées, sans catégorie.
    pub fn delete_theme_category(&self, id: &str) -> Result<()> {
        let conn = self.conn();
        conn.execute(
            "UPDATE themes SET category_id = NULL WHERE category_id = ?1",
            [id],
        )?;
        conn.execute("DELETE FROM theme_categories WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn list_themes(&self) -> Result<Vec<Theme>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM themes WHERE deleted_at IS NULL ORDER BY sort_key, created_at"
        ))?;
        let rows = stmt.query_map([], row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_theme(
        &self,
        title: &str,
        category_id: Option<String>,
        format: Option<String>,
        actor: &Actor,
    ) -> Result<Theme> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("idée vide".into()));
        }
        check_format(&format)?;
        let conn = self.conn();
        let max: f64 =
            conn.query_row("SELECT COALESCE(MAX(sort_key), 0) FROM themes", [], |r| {
                r.get(0)
            })?;
        let id = new_id();
        let ts = now();
        conn.execute(
            "INSERT INTO themes (id, title, category_id, format, sort_key, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![id, title, category_id, format, max + 1.0, ts],
        )?;
        log(&conn, actor, "theme", &id, "create", None, None)?;
        Ok(conn.query_row(
            &format!("SELECT {COLS} FROM themes WHERE id = ?1"),
            [&id],
            row,
        )?)
    }

    pub fn update_theme(&self, id: &str, patch: ThemePatch, actor: &Actor) -> Result<Theme> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id FROM themes WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("idée {id}")))?;
        if let Some(t) = &patch.title {
            if t.trim().is_empty() {
                return Err(Error::Invalid("idée vide".into()));
            }
            conn.execute(
                "UPDATE themes SET title = ?2 WHERE id = ?1",
                params![id, t.trim()],
            )?;
        }
        if let Some(c) = &patch.category_id {
            conn.execute(
                "UPDATE themes SET category_id = ?2 WHERE id = ?1",
                params![id, c],
            )?;
        }
        if let Some(f) = &patch.format {
            check_format(f)?;
            conn.execute(
                "UPDATE themes SET format = ?2 WHERE id = ?1",
                params![id, f],
            )?;
        }
        if let Some(d) = &patch.description {
            conn.execute(
                "UPDATE themes SET description = ?2 WHERE id = ?1",
                params![id, d],
            )?;
        }
        if let Some(n) = &patch.notes {
            conn.execute("UPDATE themes SET notes = ?2 WHERE id = ?1", params![id, n])?;
        }
        conn.execute(
            "UPDATE themes SET updated_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        log(&conn, actor, "theme", id, "update", None, None)?;
        Ok(conn.query_row(
            &format!("SELECT {COLS} FROM themes WHERE id = ?1"),
            [id],
            row,
        )?)
    }

    pub fn delete_theme(&self, id: &str, actor: &Actor) -> Result<()> {
        let conn = self.conn();
        conn.execute(
            "UPDATE themes SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        log(&conn, actor, "theme", id, "delete", None, None)
    }

    /// Une idée au hasard parmi celles pas encore explorées (éventuellement d'une catégorie).
    pub fn random_theme(&self, category_id: Option<&str>, seed: u64) -> Result<Option<Theme>> {
        let pool: Vec<Theme> = self
            .list_themes()?
            .into_iter()
            .filter(|t| {
                t.page_id.is_none()
                    && category_id.map_or(true, |c| t.category_id.as_deref() == Some(c))
            })
            .collect();
        Ok(pick(&pool, seed).cloned())
    }

    /// Transforme l'idée en fiche du carnet. Si elle a déjà été explorée, renvoie
    /// la fiche existante : jamais de doublon.
    pub fn explore_theme(&self, id: &str, opts: ExploreOptions, actor: &Actor) -> Result<String> {
        let theme = {
            let conn = self.conn();
            conn.query_row(
                &format!("SELECT {COLS} FROM themes WHERE id = ?1 AND deleted_at IS NULL"),
                [id],
                row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("idée {id}")))?
        };
        if let Some(pid) = &theme.page_id {
            if self
                .get_page(pid)
                .map(|p| p.deleted_at.is_none())
                .unwrap_or(false)
            {
                return Ok(pid.clone());
            }
        }
        let mut content = opts.content;
        let mut text = opts.content_text.unwrap_or_default();
        // Reprendre la description et les notes de l'idée en tête de fiche.
        let extra: Vec<String> = [theme.description.clone(), theme.notes.clone()]
            .into_iter()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .collect();
        if !extra.is_empty() {
            let paras: Vec<serde_json::Value> = extra
                .iter()
                .flat_map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(|l| l.to_string()).collect::<Vec<_>>())
                .map(|l| serde_json::json!({"type": "paragraph", "content": [{"type": "text", "text": l}]}))
                .collect();
            let callout = serde_json::json!({"type": "callout", "attrs": {"variant": "note"}, "content": paras});
            let mut doc =
                content.unwrap_or_else(|| serde_json::json!({"type": "doc", "content": []}));
            if let Some(arr) = doc.get_mut("content").and_then(|c| c.as_array_mut()) {
                arr.insert(0, callout);
            }
            text = format!("{}\n{}", extra.join("\n"), text);
            content = Some(doc);
        }
        if content.is_none() && opts.template {
            content = Some(crate::culture::card_skeleton());
        } else if let (Some(doc), true) = (content.as_mut(), opts.template) {
            // Notes de l'idée en tête, puis le squelette.
            if let (Some(arr), Some(sk)) = (
                doc.get_mut("content").and_then(|c| c.as_array_mut()),
                crate::culture::card_skeleton()
                    .get("content")
                    .and_then(|c| c.as_array())
                    .cloned(),
            ) {
                arr.extend(sk);
            }
        }
        if let Some(doc) = &content {
            text = crate::pages::doc_text(doc);
        }
        let card = self.create_card(
            NewCard {
                title: theme.title.clone(),
                domain_id: opts.domain_id,
                format: opts.format.or(theme.format.clone()),
                status_id: None,
                date: None,
                content,
                content_text: Some(text),
                template: false,
            },
            actor,
        )?;
        let conn = self.conn();
        conn.execute(
            "UPDATE themes SET page_id = ?2, explored_at = ?3, updated_at = ?3 WHERE id = ?1",
            params![id, card.page_id, now()],
        )?;
        log(&conn, actor, "theme", id, "explore", None, None)?;
        Ok(card.page_id)
    }

    /// Importe une banque de thèmes exportée de Notion (Markdown).
    /// `dry_run` : ne rien écrire, seulement compter (prévisualisation).
    pub fn import_theme_bank(
        &self,
        md: &str,
        dry_run: bool,
        actor: &Actor,
    ) -> Result<ImportReport> {
        let (parsed, skipped) = parse_theme_bank(md);
        let with_format = parsed.iter().filter(|p| p.format.is_some()).count();
        let looks_like_bank = !parsed.is_empty() && with_format * 10 >= parsed.len() * 6;
        let mut report = ImportReport {
            skipped,
            looks_like_bank,
            ..Default::default()
        };
        if !looks_like_bank && !dry_run {
            return Err(Error::Invalid("ce fichier ne ressemble pas à une banque de thèmes (il s’agit peut-être d’une fiche du carnet)".into()));
        }
        let mut cats = self.theme_categories()?;
        let existing: std::collections::HashSet<(Option<String>, String)> = {
            let by_id: std::collections::HashMap<String, String> =
                cats.iter().map(|c| (c.id.clone(), norm(&c.name))).collect();
            self.list_themes()?
                .into_iter()
                .map(|t| {
                    (
                        t.category_id.and_then(|c| by_id.get(&c).cloned()),
                        norm(&t.title),
                    )
                })
                .collect()
        };
        let mut seen_cats = std::collections::HashSet::new();
        let mut seen_new = std::collections::HashSet::new();
        for p in parsed {
            report.themes_found += 1;
            let cat_norm = p.category.as_ref().map(|(_, n)| norm(n));
            if let Some(n) = &cat_norm {
                if seen_cats.insert(n.clone()) {
                    report.categories_found += 1;
                }
            }
            let key = (cat_norm.clone(), norm(&p.title));
            if existing.contains(&key) || !seen_new.insert(key) {
                report.duplicates += 1;
                continue;
            }
            report.themes_created += 1;
            if dry_run {
                continue;
            }
            let category_id = match &p.category {
                Some((emoji, name)) => match cats.iter().find(|c| norm(&c.name) == norm(name)) {
                    Some(c) => Some(c.id.clone()),
                    None => {
                        let c = self.create_theme_category(name, emoji.clone())?;
                        report.categories_created += 1;
                        let id = c.id.clone();
                        cats.push(c);
                        Some(id)
                    }
                },
                None => None,
            };
            self.add_theme(&p.title, category_id, p.format, actor)?;
        }
        if dry_run {
            let known: std::collections::HashSet<String> =
                cats.iter().map(|c| norm(&c.name)).collect();
            report.categories_created =
                seen_cats.iter().filter(|n| !known.contains(*n)).count() as u32;
        }
        Ok(report)
    }

    /// Supprime une catégorie et toutes ses idées non encore explorées.
    pub fn delete_theme_category_with_themes(&self, id: &str, actor: &Actor) -> Result<u32> {
        let conn = self.conn();
        let n = conn.execute(
            "UPDATE themes SET deleted_at = ?2 WHERE category_id = ?1 AND deleted_at IS NULL AND page_id IS NULL",
            params![id, now()],
        )?;
        conn.execute(
            "UPDATE themes SET category_id = NULL WHERE category_id = ?1",
            [id],
        )?;
        conn.execute("DELETE FROM theme_categories WHERE id = ?1", [id])?;
        log(&conn, actor, "theme_category", id, "delete", None, None)?;
        Ok(n as u32)
    }

    /// Une seule fois : retire un import raté (une fiche importée par erreur
    /// comme banque : catégories « 03 — … », idées sans format), puis intègre
    /// la banque de thèmes reprise de Notion.
    pub fn seed_theme_bank(&self) -> Result<()> {
        if self.setting("themeBankSeeded")?.is_some() {
            return Ok(());
        }
        let bad: Vec<String> = self
            .theme_categories()?
            .into_iter()
            .filter(|c| {
                let mut ch = c.name.chars();
                let digits = ch.next().is_some_and(|x| x.is_ascii_digit())
                    && ch.next().is_some_and(|x| x.is_ascii_digit());
                let rest: String = ch.collect();
                digits && rest.trim_start().starts_with(['—', '–', '-'])
            })
            .map(|c| c.id)
            .collect();
        for id in bad {
            let clean: bool = self.conn().query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM themes WHERE category_id = ?1 AND deleted_at IS NULL AND (format IS NOT NULL OR page_id IS NOT NULL))",
                [&id],
                |r| r.get(0),
            )?;
            if clean {
                self.delete_theme_category_with_themes(&id, &Actor::System)?;
            }
        }
        self.import_theme_bank(NOTION_BANK, false, &Actor::System)?;
        self.set_setting("themeBankSeeded", &serde_json::Value::Bool(true))
    }

    /// Recherche dans les idées (titre, description, notes), sans accents.
    pub fn search_themes(&self, query: &str, limit: usize) -> Result<Vec<Theme>> {
        let terms: Vec<String> = norm(query)
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        if terms.is_empty() {
            return Ok(vec![]);
        }
        Ok(self
            .list_themes()?
            .into_iter()
            .filter(|t| {
                let hay = norm(&format!(
                    "{} {} {}",
                    t.title,
                    t.description.as_deref().unwrap_or(""),
                    t.notes.as_deref().unwrap_or("")
                ));
                terms.iter().all(|w| hay.contains(w.as_str()))
            })
            .take(limit)
            .collect())
    }
}

/// Tirage simple, sans dépendance : l'interface fournit une graine aléatoire.
mod rand_free {
    pub fn pick<T>(items: &[T], seed: u64) -> Option<&T> {
        if items.is_empty() {
            return None;
        }
        // Mélange de la graine (splitmix64) pour éviter les motifs.
        let mut z = seed.wrapping_add(0x9E3779B97F4A7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^= z >> 31;
        items.get((z % items.len() as u64) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Banque de thèmes\n\n<aside>\n🧭\n\n- **Panorama** = comprendre\n</aside>\n\n## 🏺 Égypte ancienne\n\n- **Panorama** — Comprendre l’Égypte ancienne : grandes périodes et repères\n- **Focus** — Hatchepsout : comment une femme est devenue pharaon\n\n## 🏛️ Mythologies\n\n- **Focus** — Méduse : du monstre antique à l’icône féministe\n- Une idée sans format\n- **Focus** — Méduse : du monstre antique à l’icône féministe\n";

    #[test]
    fn parse_notion_bank() {
        let (items, skipped) = parse_theme_bank(SAMPLE);
        assert!(skipped.is_empty());
        assert_eq!(
            items.len(),
            5,
            "les puces de l’encadré d’intro sont ignorées"
        );
        assert_eq!(
            items[0].category,
            Some((Some("🏺".into()), "Égypte ancienne".into()))
        );
        assert_eq!(items[0].format.as_deref(), Some("panorama"));
        assert_eq!(
            items[1].title,
            "Hatchepsout : comment une femme est devenue pharaon"
        );
        assert_eq!(items[3].format, None);
        assert_eq!(items[3].title, "Une idée sans format");
    }

    #[test]
    fn import_preview_then_import_without_duplicates() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let preview = a.import_theme_bank(SAMPLE, true, &Actor::System).unwrap();
        assert_eq!(preview.themes_created, 4);
        assert_eq!(preview.duplicates, 1);
        assert_eq!(preview.categories_created, 2);
        assert!(
            a.list_themes().unwrap().is_empty(),
            "la prévisualisation n’écrit rien"
        );
        let r = a.import_theme_bank(SAMPLE, false, &Actor::System).unwrap();
        assert_eq!((r.themes_created, r.categories_created), (4, 2));
        let again = a.import_theme_bank(SAMPLE, false, &Actor::System).unwrap();
        assert_eq!(
            again.themes_created, 0,
            "un second import ne crée aucun doublon"
        );
        assert_eq!(
            a.theme_categories().unwrap()[0].emoji.as_deref(),
            Some("🏺")
        );
        assert_eq!(a.search_themes("meduse feministe", 5).unwrap().len(), 1);
    }

    #[test]
    fn seed_bank_once_and_clean_bad_import() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        // Simule l'import raté d'une fiche Notion.
        let bad = a
            .create_theme_category("05 — Méduse dans l’art", None)
            .unwrap();
        a.add_theme("Image", Some(bad.id.clone()), None, &Actor::User)
            .unwrap();
        let mine = a
            .add_theme("Mon idée à moi", None, None, &Actor::User)
            .unwrap();
        a.seed_theme_bank().unwrap();
        a.seed_theme_bank().unwrap();
        let all = a.list_themes().unwrap();
        assert_eq!(
            all.len(),
            391 + 1,
            "banque intégrée + idée personnelle, sans l’import raté"
        );
        assert!(all.iter().any(|t| t.id == mine.id));
        assert!(a
            .theme_categories()
            .unwrap()
            .iter()
            .all(|c| !c.name.starts_with("05")));
        assert_eq!(a.theme_categories().unwrap().len(), 27);
        assert!(!NOTION_BANK.contains("version accessible"));
        // Un fichier qui n'est pas une banque est refusé.
        let fiche = "# Méduse\n\n## 01 — Les bases\n\n- Qui est Méduse ?\n- Le récit\n";
        assert!(
            !a.import_theme_bank(fiche, true, &Actor::User)
                .unwrap()
                .looks_like_bank
        );
        assert!(a.import_theme_bank(fiche, false, &Actor::User).is_err());
    }

    #[test]
    fn explore_creates_card_once() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.seed_culture_defaults().unwrap();
        let t = a
            .add_theme("Méduse", None, Some("focus".into()), &Actor::User)
            .unwrap();
        a.update_theme(
            &t.id,
            ThemePatch {
                notes: Some(Some("Lire Ovide".into())),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        assert!(a.random_theme(None, 42).unwrap().is_some());
        let opts = || ExploreOptions {
            domain_id: None,
            format: None,
            template: true,
            content: None,
            content_text: None,
        };
        let pid = a.explore_theme(&t.id, opts(), &Actor::User).unwrap();
        assert_eq!(
            a.explore_theme(&t.id, opts(), &Actor::User).unwrap(),
            pid,
            "pas de doublon"
        );
        let card = a.get_card(&pid).unwrap();
        assert_eq!(
            (card.title.as_str(), card.format.as_str()),
            ("Méduse", "focus")
        );
        assert!(a
            .get_page(&pid)
            .unwrap()
            .content
            .to_string()
            .contains("Lire Ovide"));
        assert!(
            a.random_theme(None, 1).unwrap().is_none(),
            "une idée explorée ne sort plus au hasard"
        );
    }
}

#[cfg(test)]
mod real_export {
    /// Vérification manuelle sur un vrai export : ATLAS_BANK_MD=chemin cargo test -- --ignored
    #[test]
    #[ignore]
    fn parse_real_export() {
        let Ok(path) = std::env::var("ATLAS_BANK_MD") else {
            return;
        };
        let md = std::fs::read_to_string(path).unwrap();
        let (items, skipped) = super::parse_theme_bank(&md);
        let cats: std::collections::BTreeSet<_> = items
            .iter()
            .filter_map(|i| i.category.clone())
            .map(|c| c.1)
            .collect();
        let no_fmt = items.iter().filter(|i| i.format.is_none()).count();
        println!(
            "{} idées, {} catégories, {} sans format, {} ignorées",
            items.len(),
            cats.len(),
            no_fmt,
            skipped.len()
        );
        for s in skipped.iter().take(5) {
            println!("ignorée : {s}");
        }
        for i in items.iter().filter(|i| i.format.is_none()).take(5) {
            println!("sans format : {}", i.title);
        }
    }
}
