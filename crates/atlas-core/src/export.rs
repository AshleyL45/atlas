//! Exports (pour ne jamais être prisonnière d'Atlas) et restauration d'une sauvegarde.
//!
//! L'export complet est une archive ZIP lisible sans Atlas : chaque page en
//! Markdown, rangée par espace, les images, et toutes les données
//! structurées (séances, flashcards, banque de thèmes…) dans `atlas.json`.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::backup::BackupInfo;
use crate::error::{Error, Result};
use crate::markdown::doc_to_markdown;
use crate::Atlas;

pub const EXPORT_DIR: &str = "exports";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportInfo {
    pub path: String,
    pub file_name: String,
    pub pages: usize,
    pub medias: usize,
    pub size: u64,
}

fn space_folder(space: &str) -> String {
    match space {
        "notes" => "Notes personnelles".into(),
        "journal" => "Mon quotidien".into(),
        "culture" => "Carnet de culture".into(),
        "cours" => "Cours et fiches".into(),
        "lecture" => "Lectures".into(),
        other => other.to_string(),
    }
}

/// Nom de fichier sûr sous Windows.
pub fn safe_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = trimmed.trim_end_matches('.').trim();
    let mut s: String = trimmed.chars().take(80).collect();
    if s.is_empty() {
        s = "Sans titre".into();
    }
    s
}

/// Remplace les images internes (`atlas-media:fichier`) par un chemin relatif.
fn media_links(md: &str, prefix: &str) -> String {
    md.replace("](atlas-media:", &format!("]({prefix}"))
}

fn page_markdown(title: &str, content: &serde_json::Value, media_prefix: &str) -> String {
    let body = media_links(&doc_to_markdown(content), media_prefix);
    format!(
        "# {}\n\n{}",
        if title.is_empty() {
            "Sans titre"
        } else {
            title
        },
        body
    )
}

impl Atlas {
    pub fn export_dir(&self) -> PathBuf {
        self.data_dir().join(EXPORT_DIR)
    }

    /// Toutes les tables (hors index de recherche) sous forme de JSON.
    fn dump_tables(
        &self,
    ) -> Result<BTreeMap<String, Vec<serde_json::Map<String, serde_json::Value>>>> {
        let conn = self.conn();
        let tables: Vec<String> = {
            let mut stmt = conn.prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '%_fts%' ORDER BY name",
            )?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut out = BTreeMap::new();
        for t in tables {
            let mut stmt = conn.prepare(&format!("SELECT * FROM \"{t}\""))?;
            let cols: Vec<String> = stmt.column_names().iter().map(|c| c.to_string()).collect();
            let mut rows = stmt.query([])?;
            let mut list = vec![];
            while let Some(row) = rows.next()? {
                let mut obj = serde_json::Map::new();
                for (i, c) in cols.iter().enumerate() {
                    let v = match row.get_ref(i)? {
                        ValueRef::Null => serde_json::Value::Null,
                        ValueRef::Integer(n) => n.into(),
                        ValueRef::Real(f) => f.into(),
                        ValueRef::Text(s) => {
                            let s = String::from_utf8_lossy(s).to_string();
                            // Les documents de l'éditeur sont gardés comme JSON, pas comme texte.
                            if c == "content" && s.starts_with('{') {
                                serde_json::from_str(&s).unwrap_or(serde_json::Value::String(s))
                            } else {
                                serde_json::Value::String(s)
                            }
                        }
                        ValueRef::Blob(_) => serde_json::Value::Null,
                    };
                    obj.insert(c.clone(), v);
                }
                list.push(obj);
            }
            out.insert(t, list);
        }
        Ok(out)
    }

    /// Export complet dans `exports\Atlas_export_<date>.zip`.
    pub fn export_all(&self) -> Result<ExportInfo> {
        std::fs::create_dir_all(self.export_dir())?;
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M");
        let file_name = format!("Atlas_export_{stamp}.zip");
        let path = self.export_dir().join(&file_name);
        let file = std::fs::File::create(&path)?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let zerr = |e: zip::result::ZipError| Error::Io(std::io::Error::other(e.to_string()));

        zip.start_file("LISEZMOI.txt", opts).map_err(zerr)?;
        zip.write_all(
            "Export d'Atlas\r\n\r\n\
             pages\\   chaque page en Markdown (lisible par Obsidian, Notion, Word, un éditeur de texte…), rangée par espace.\r\n\
             medias\\  les images et fichiers ajoutés aux pages.\r\n\
             atlas.json  toutes les données (séances, flashcards, banque de thèmes, calendrier…), pour une autre application.\r\n\r\n\
             Pour revenir en arrière dans Atlas, utilisez plutôt les sauvegardes (Paramètres, Données).\r\n"
                .as_bytes(),
        )?;

        // Pages en Markdown.
        let pages: Vec<(String, String, String, String)> = {
            let conn = self.conn();
            let mut stmt = conn.prepare("SELECT id, space, title, content FROM pages WHERE deleted_at IS NULL ORDER BY space, title")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut used: HashSet<String> = HashSet::new();
        for (_, space, title, content) in &pages {
            let content: serde_json::Value = serde_json::from_str(content).unwrap_or_default();
            let folder = space_folder(space);
            let base = safe_name(title);
            let mut name = format!("pages/{folder}/{base}.md");
            let mut n = 2;
            while !used.insert(name.to_lowercase()) {
                name = format!("pages/{folder}/{base} ({n}).md");
                n += 1;
            }
            zip.start_file(&name, opts).map_err(zerr)?;
            zip.write_all(page_markdown(title, &content, "../../medias/").as_bytes())?;
        }

        // Médias.
        let mut medias = 0;
        if let Ok(entries) = std::fs::read_dir(self.media_dir()) {
            for e in entries.flatten() {
                if e.path().is_file() {
                    zip.start_file(format!("medias/{}", e.file_name().to_string_lossy()), opts)
                        .map_err(zerr)?;
                    zip.write_all(&std::fs::read(e.path())?)?;
                    medias += 1;
                }
            }
        }

        // Données structurées.
        zip.start_file("atlas.json", opts).map_err(zerr)?;
        let dump = serde_json::json!({
            "application": "Atlas",
            "version": env!("CARGO_PKG_VERSION"),
            "exporteLe": crate::util::now(),
            "tables": self.dump_tables()?,
        });
        zip.write_all(serde_json::to_string_pretty(&dump)?.as_bytes())?;
        zip.finish().map_err(zerr)?;

        Ok(ExportInfo {
            path: path.display().to_string(),
            file_name,
            pages: pages.len(),
            medias,
            size: std::fs::metadata(&path)?.len(),
        })
    }

    /// Une page en Markdown dans `exports\`, images comprises (chemins relatifs).
    pub fn export_page_markdown(&self, page_id: &str) -> Result<ExportInfo> {
        let page = self.get_page(page_id)?;
        std::fs::create_dir_all(self.export_dir())?;
        let base = safe_name(&page.title);
        let mut file_name = format!("{base}.md");
        let mut n = 2;
        while self.export_dir().join(&file_name).exists() {
            file_name = format!("{base} ({n}).md");
            n += 1;
        }
        let path = self.export_dir().join(&file_name);
        std::fs::write(
            &path,
            page_markdown(&page.title, &page.content, "../medias/"),
        )?;
        Ok(ExportInfo {
            path: path.display().to_string(),
            file_name,
            pages: 1,
            medias: 0,
            size: std::fs::metadata(&path)?.len(),
        })
    }

    /// Remet la base dans l'état d'une sauvegarde. L'état actuel est d'abord
    /// sauvegardé (« avant-restauration »), pour pouvoir revenir en arrière.
    pub fn restore_backup(&self, file_name: &str) -> Result<BackupInfo> {
        if file_name.contains(['/', '\\'])
            || !file_name.starts_with("atlas_")
            || !file_name.ends_with(".db")
        {
            return Err(Error::Invalid("nom de sauvegarde".into()));
        }
        let src_path = self.backup_dir().join(file_name);
        if !src_path.is_file() {
            return Err(Error::NotFound(format!("sauvegarde {file_name}")));
        }
        check_backup(&src_path)?;
        let safety = self.backup_named("avant-restauration")?;
        let src = Connection::open_with_flags(&src_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut conn = self.conn();
        {
            let b = rusqlite::backup::Backup::new(&src, &mut conn)?;
            b.run_to_completion(256, std::time::Duration::ZERO, None)?;
        }
        crate::db::migrate(&mut conn)?;
        Ok(safety)
    }
}

/// Vérifie qu'un fichier est bien une base Atlas intacte.
fn check_backup(path: &Path) -> Result<()> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let ok: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    let has_pages: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'pages')",
        [],
        |r| r.get(0),
    )?;
    if ok != "ok" || !has_pages {
        return Err(Error::Invalid(
            "cette sauvegarde est abîmée ou n'est pas une base Atlas".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::Actor;
    use crate::pages::{NewPage, PagePatch};

    #[test]
    fn export_and_restore() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let p = a
            .create_page(
                NewPage {
                    space: "culture".into(),
                    title: Some("Méduse : mythe/icône".into()),
                    content: Some(serde_json::json!({"type": "doc", "content": [
                        {"type": "paragraph", "content": [{"type": "text", "text": "Gorgone"}]},
                        {"type": "image", "attrs": {"src": "atlas-media:abc.png"}}]})),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        std::fs::write(a.media_dir().join("abc.png"), b"png").unwrap();
        let info = a.export_all().unwrap();
        assert_eq!((info.pages, info.medias), (1, 1));
        let mut z = zip::ZipArchive::new(std::fs::File::open(&info.path).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len())
            .map(|i| z.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(
            names.contains(&"pages/Carnet de culture/Méduse mythe icône.md".to_string()),
            "{names:?}"
        );
        assert!(
            names.contains(&"atlas.json".to_string())
                && names.contains(&"medias/abc.png".to_string())
        );
        let mut md = String::new();
        std::io::Read::read_to_string(
            &mut z
                .by_name("pages/Carnet de culture/Méduse mythe icône.md")
                .unwrap(),
            &mut md,
        )
        .unwrap();
        assert!(md.starts_with("# Méduse : mythe/icône") && md.contains("](../../medias/abc.png)"));
        let mut json = String::new();
        std::io::Read::read_to_string(&mut z.by_name("atlas.json").unwrap(), &mut json).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v["tables"]["pages"][0]["content"].is_object());

        let single = a.export_page_markdown(&p.id).unwrap();
        assert!(std::fs::read_to_string(&single.path)
            .unwrap()
            .contains("](../medias/abc.png)"));

        // Restauration : on revient à l'état de la sauvegarde.
        let b = a.backup_now(false).unwrap();
        a.update_page(
            &p.id,
            PagePatch {
                title: Some("Changé".into()),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        let safety = a.restore_backup(&b.file_name).unwrap();
        assert!(safety.file_name.contains("avant-restauration"));
        assert_eq!(a.get_page(&p.id).unwrap().title, "Méduse : mythe/icône");
        // Et l'on peut annuler la restauration.
        a.restore_backup(&safety.file_name).unwrap();
        assert_eq!(a.get_page(&p.id).unwrap().title, "Changé");
        assert!(a.restore_backup("../atlas.db").is_err());
    }
}
