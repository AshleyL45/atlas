//! # atlas-core
//!
//! Toute la logique métier d'Atlas vit ici : schéma de la base, pages,
//! réglages, médias, sauvegardes et journal des modifications.
//!
//! L'interface (commandes Tauri) et le futur serveur MCP utilisent ce même
//! module, ce qui garantit que les deux appliquent exactement les mêmes règles.

pub mod actor;
pub mod agenda;
pub mod ai;
pub mod backup;
pub mod cards;
pub mod culture;
pub mod daily;
pub mod db;
pub mod error;
pub mod export;
pub mod inbox;
pub mod learning;
pub mod markdown;
pub mod mcp;
pub mod media;
pub mod pages;
pub mod reading;
pub mod settings;
pub mod themes;
pub(crate) mod util;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

pub use actor::Actor;
pub use error::{Error, Result};

/// Nom du fichier de base de données dans le dossier de données.
pub const DB_FILE: &str = "atlas.db";
/// Sous-dossier des images et pièces jointes.
pub const MEDIA_DIR: &str = "medias";
/// Sous-dossier des sauvegardes automatiques et manuelles.
pub const BACKUP_DIR: &str = "sauvegardes";

/// Point d'entrée : un dossier de données ouvert.
pub struct Atlas {
    data_dir: PathBuf,
    conn: Mutex<Connection>,
}

impl Atlas {
    /// Ouvre (ou crée) le dossier de données et applique les migrations.
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self> {
        let data_dir = data_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(data_dir.join(MEDIA_DIR))?;
        std::fs::create_dir_all(data_dir.join(BACKUP_DIR))?;
        let conn = db::open(&data_dir.join(DB_FILE))?;
        Ok(Self {
            data_dir,
            conn: Mutex::new(conn),
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn media_dir(&self) -> PathBuf {
        self.data_dir.join(MEDIA_DIR)
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join(BACKUP_DIR)
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        // Un verrou empoisonné signifie qu'un thread a paniqué au milieu d'une
        // opération ; SQLite a déjà annulé la transaction, on peut continuer.
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }
}
