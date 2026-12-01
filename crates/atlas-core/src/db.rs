//! Ouverture de la base SQLite et migrations du schéma.
//!
//! Chaque migration est appliquée une seule fois, dans l'ordre, et le numéro
//! de version est conservé dans `PRAGMA user_version`. On n'efface jamais une
//! migration publiée : on en ajoute une nouvelle.

use std::path::Path;

use rusqlite::Connection;

use crate::Result;

const MIGRATIONS: &[&str] = &[
    // v1 — fondations : réglages, pages, versions, médias, journal, recherche.
    r#"
    CREATE TABLE settings (
        key        TEXT PRIMARY KEY,
        value      TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    -- Une page = tout contenu rédigé (note, fiche de culture, cours, chapitre…).
    -- `space` dit à quel espace elle appartient ; `content` est le document
    -- de l'éditeur (JSON), `content_text` sa version texte pour la recherche.
    CREATE TABLE pages (
        id           TEXT PRIMARY KEY,
        space        TEXT NOT NULL,
        parent_id    TEXT REFERENCES pages(id),
        title        TEXT NOT NULL DEFAULT '',
        icon         TEXT,
        cover_media  TEXT,
        content      TEXT NOT NULL DEFAULT '{}',
        content_text TEXT NOT NULL DEFAULT '',
        sort_key     REAL NOT NULL DEFAULT 0,
        created_at   TEXT NOT NULL,
        updated_at   TEXT NOT NULL,
        deleted_at   TEXT
    );
    CREATE INDEX idx_pages_space ON pages(space, deleted_at, updated_at);
    CREATE INDEX idx_pages_parent ON pages(parent_id);

    CREATE TABLE page_versions (
        id         TEXT PRIMARY KEY,
        page_id    TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
        title      TEXT NOT NULL,
        content    TEXT NOT NULL,
        actor      TEXT NOT NULL,
        created_at TEXT NOT NULL
    );
    CREATE INDEX idx_versions_page ON page_versions(page_id, created_at);

    CREATE TABLE media (
        id            TEXT PRIMARY KEY,
        file_name     TEXT NOT NULL UNIQUE,
        original_name TEXT,
        mime          TEXT,
        size          INTEGER NOT NULL DEFAULT 0,
        created_at    TEXT NOT NULL
    );

    -- Journal de toutes les modifications : qui, quoi, avant, après.
    -- Permet d'afficher et d'annuler ce qu'une IA a changé.
    CREATE TABLE change_log (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        at        TEXT NOT NULL,
        actor     TEXT NOT NULL,
        entity    TEXT NOT NULL,
        entity_id TEXT NOT NULL,
        op        TEXT NOT NULL,
        before    TEXT,
        after     TEXT,
        undone_at TEXT
    );
    CREATE INDEX idx_log_entity ON change_log(entity, entity_id);
    CREATE INDEX idx_log_actor ON change_log(actor, at);

    -- Recherche plein texte, insensible aux accents.
    CREATE VIRTUAL TABLE pages_fts USING fts5(
        title, content_text,
        content='pages', content_rowid='rowid',
        tokenize='unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER pages_ai AFTER INSERT ON pages BEGIN
        INSERT INTO pages_fts(rowid, title, content_text)
        VALUES (new.rowid, new.title, new.content_text);
    END;
    CREATE TRIGGER pages_ad AFTER DELETE ON pages BEGIN
        INSERT INTO pages_fts(pages_fts, rowid, title, content_text)
        VALUES ('delete', old.rowid, old.title, old.content_text);
    END;
    CREATE TRIGGER pages_au AFTER UPDATE OF title, content_text ON pages BEGIN
        INSERT INTO pages_fts(pages_fts, rowid, title, content_text)
        VALUES ('delete', old.rowid, old.title, old.content_text);
        INSERT INTO pages_fts(rowid, title, content_text)
        VALUES (new.rowid, new.title, new.content_text);
    END;
    "#,
];

pub fn open(path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn schema_version(conn: &Connection) -> Result<usize> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let current = schema_version(conn)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.db");
        let c = open(&p).unwrap();
        assert_eq!(schema_version(&c).unwrap(), MIGRATIONS.len());
        drop(c);
        let c = open(&p).unwrap();
        assert_eq!(schema_version(&c).unwrap(), MIGRATIONS.len());
    }
}
