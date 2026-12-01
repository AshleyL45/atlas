//! Sauvegardes de la base dans le sous-dossier `sauvegardes`.
//!
//! La copie utilise l'API de sauvegarde de SQLite : elle est cohérente même
//! pendant que l'application tourne. Les médias, eux, ne sont jamais modifiés
//! après leur ajout, donc le dossier `medias` se sauvegarde par simple copie.

use std::path::PathBuf;

use rusqlite::DatabaseName;
use serde::Serialize;

use crate::{Atlas, Result};

/// Nombre de sauvegardes automatiques conservées.
pub const KEEP_AUTO_BACKUPS: usize = 14;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub path: String,
    pub size: u64,
    pub automatic: bool,
}

impl Atlas {
    /// Sauvegarde immédiate. `automatic` sert au tri et au nettoyage.
    pub fn backup_now(&self, automatic: bool) -> Result<BackupInfo> {
        let info = self.backup_named(if automatic { "auto" } else { "manuelle" })?;
        if automatic {
            self.prune_auto_backups()?;
        }
        Ok(info)
    }

    /// Sauvegarde nommée `atlas_<prefix>_<date>.db`.
    pub fn backup_named(&self, prefix: &str) -> Result<BackupInfo> {
        let automatic = prefix == "auto";
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let mut file_name = format!("atlas_{prefix}_{stamp}.db");
        let mut n = 2;
        while self.backup_dir().join(&file_name).exists() {
            file_name = format!("atlas_{prefix}_{stamp}_{n}.db");
            n += 1;
        }
        let path = self.backup_dir().join(&file_name);
        {
            let conn = self.conn();
            conn.backup(DatabaseName::Main, &path, None)?;
        }
        let size = std::fs::metadata(&path)?.len();
        Ok(BackupInfo {
            file_name,
            path: path.display().to_string(),
            size,
            automatic,
        })
    }

    /// Fait une sauvegarde automatique si aucune n'a été faite aujourd'hui.
    pub fn daily_backup_if_needed(&self) -> Result<Option<BackupInfo>> {
        let today = format!("atlas_auto_{}", chrono::Local::now().format("%Y-%m-%d"));
        let done = self
            .list_backups()?
            .iter()
            .any(|b| b.file_name.starts_with(&today));
        if done {
            Ok(None)
        } else {
            self.backup_now(true).map(Some)
        }
    }

    pub fn list_backups(&self) -> Result<Vec<BackupInfo>> {
        let mut out = vec![];
        for entry in std::fs::read_dir(self.backup_dir())? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("atlas_") && name.ends_with(".db") {
                out.push(BackupInfo {
                    automatic: name.starts_with("atlas_auto_"),
                    path: entry.path().display().to_string(),
                    size: entry.metadata()?.len(),
                    file_name: name,
                });
            }
        }
        // Les noms contiennent la date : un tri alphabétique inverse = plus récent d'abord.
        out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
        Ok(out)
    }

    fn prune_auto_backups(&self) -> Result<()> {
        let autos: Vec<PathBuf> = self
            .list_backups()?
            .into_iter()
            .filter(|b| b.automatic)
            .map(|b| PathBuf::from(b.path))
            .collect();
        for old in autos.into_iter().skip(KEEP_AUTO_BACKUPS) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages::NewPage, Actor};

    #[test]
    fn backup_is_a_valid_database() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.create_page(
            NewPage {
                space: "notes".into(),
                title: Some("Test".into()),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        let b = a.backup_now(false).unwrap();
        let copy = rusqlite::Connection::open(&b.path).unwrap();
        let n: i64 = copy
            .query_row("SELECT COUNT(*) FROM pages", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        assert!(a.daily_backup_if_needed().unwrap().is_some());
        assert!(a.daily_backup_if_needed().unwrap().is_none());
    }
}
