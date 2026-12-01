//! Images et pièces jointes, copiées dans le sous-dossier `medias`.

use std::path::PathBuf;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::util::{new_id, now};
use crate::{Atlas, Error, Result};

/// 50 Mo par fichier.
pub const MAX_MEDIA_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub id: String,
    /// Nom du fichier dans `medias/` : c'est lui qu'on référence dans les pages.
    pub file_name: String,
    pub original_name: Option<String>,
    pub mime: String,
    pub size: i64,
}

/// Types acceptés : extension → type MIME.
pub fn mime_for(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "txt" => "text/plain",
        "epub" => "application/epub+zip",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        _ => return None,
    })
}

/// Un nom de fichier média valide : `<uuid>.<ext>`, sans chemin.
pub fn is_safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && name.matches('.').count() == 1
}

impl Atlas {
    pub fn save_media(&self, original_name: &str, bytes: &[u8]) -> Result<Media> {
        if bytes.is_empty() {
            return Err(Error::Invalid("fichier vide".into()));
        }
        if bytes.len() > MAX_MEDIA_BYTES {
            return Err(Error::Invalid(
                "fichier trop volumineux (50 Mo maximum)".into(),
            ));
        }
        let ext = original_name
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let mime = mime_for(&ext).ok_or_else(|| {
            Error::Invalid(format!("type de fichier non pris en charge : .{ext}"))
        })?;
        let id = new_id();
        let file_name = format!("{id}.{ext}");
        std::fs::write(self.media_dir().join(&file_name), bytes)?;
        let conn = self.conn();
        conn.execute(
            "INSERT INTO media (id, file_name, original_name, mime, size, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, file_name, original_name, mime, bytes.len() as i64, now()],
        )?;
        Ok(Media {
            id,
            file_name,
            original_name: Some(original_name.to_string()),
            mime: mime.into(),
            size: bytes.len() as i64,
        })
    }

    /// Chemin d'un média à partir de son nom de fichier, ou `None` si le nom
    /// est suspect ou inconnu (aucun accès possible hors du dossier `medias`).
    pub fn media_path(&self, file_name: &str) -> Option<(PathBuf, String)> {
        if !is_safe_file_name(file_name) {
            return None;
        }
        let ext = file_name.rsplit('.').next()?.to_ascii_lowercase();
        let mime = mime_for(&ext)?.to_string();
        let path = self.media_dir().join(file_name);
        path.is_file().then_some((path, mime))
    }

    pub fn get_media(&self, file_name: &str) -> Result<Option<Media>> {
        let conn = self.conn();
        Ok(conn
            .query_row(
                "SELECT id, file_name, original_name, mime, size FROM media WHERE file_name = ?1",
                [file_name],
                |r| {
                    Ok(Media {
                        id: r.get(0)?,
                        file_name: r.get(1)?,
                        original_name: r.get(2)?,
                        mime: r.get(3)?,
                        size: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_resolve() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        let m = a.save_media("Couverture.PNG", b"\x89PNG fake").unwrap();
        assert!(m.file_name.ends_with(".png"));
        assert!(a.media_path(&m.file_name).is_some());
        assert!(a.get_media(&m.file_name).unwrap().is_some());
        assert!(a.save_media("virus.exe", b"MZ").is_err());
        for bad in [
            "../atlas.db",
            "..\\atlas.db",
            "a/b.png",
            ".png",
            "x.tar.gz",
            "",
        ] {
            assert!(a.media_path(bad).is_none(), "{bad}");
        }
    }
}
