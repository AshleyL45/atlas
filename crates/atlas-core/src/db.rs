//! Ouverture de la base SQLite et migrations du schéma.
//!
//! Chaque migration est appliquée une seule fois, dans l'ordre, et le numéro
//! de version est conservé dans `PRAGMA user_version`. On n'efface jamais une
//! migration publiée : on en ajoute une nouvelle.

use std::path::Path;

use rusqlite::Connection;

use crate::Result;

const MIGRATIONS: &[&str] = &[
    // v1 : fondations : réglages, pages, versions, médias, journal, recherche.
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
    // v2 : organisation : actions du jour, suivi, petit mot, pense-bête, agenda.
    r#"
    -- Une action (« Marcher », « Faire de l'anglais »…) et son rythme.
    -- `schedule` (JSON) : {"type":"daily"} | {"type":"weekdays","days":[1,3,5]}
    -- (1 = lundi … 7 = dimanche) | {"type":"once","date":"2026-12-01"}.
    CREATE TABLE habits (
        id          TEXT PRIMARY KEY,
        name        TEXT NOT NULL,
        icon        TEXT,
        schedule    TEXT NOT NULL DEFAULT '{"type":"daily"}',
        sort_key    REAL NOT NULL DEFAULT 0,
        archived_at TEXT,
        created_at  TEXT NOT NULL,
        updated_at  TEXT NOT NULL
    );

    -- Le suivi : une ligne par action et par jour. Cocher une action écrit ici,
    -- et le calendrier comme les statistiques lisent ici : aucune double saisie.
    CREATE TABLE habit_logs (
        habit_id   TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
        date       TEXT NOT NULL,
        done       INTEGER NOT NULL DEFAULT 0,
        updated_at TEXT NOT NULL,
        PRIMARY KEY (habit_id, date)
    );
    CREATE INDEX idx_logs_date ON habit_logs(date);

    -- Le petit mot du jour (privé). `page_id` : version longue, facultative.
    CREATE TABLE day_notes (
        date       TEXT PRIMARY KEY,
        text       TEXT NOT NULL DEFAULT '',
        mood       TEXT,
        page_id    TEXT REFERENCES pages(id),
        updated_at TEXT NOT NULL
    );

    -- Pense-bête : capture rapide, sans propriété obligatoire.
    CREATE TABLE inbox (
        id         TEXT PRIMARY KEY,
        text       TEXT NOT NULL,
        kind       TEXT,
        done_at    TEXT,
        moved_to   TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        deleted_at TEXT
    );

    -- Agenda. Dates locales : `start`/`end` = « AAAA-MM-JJ » (journée entière)
    -- ou « AAAA-MM-JJTHH:MM ». `recurrence` : null | weekly | monthly | yearly.
    -- `notified_for` : début de la dernière occurrence déjà rappelée.
    CREATE TABLE events (
        id               TEXT PRIMARY KEY,
        title            TEXT NOT NULL,
        start            TEXT NOT NULL,
        "end"            TEXT,
        all_day          INTEGER NOT NULL DEFAULT 0,
        kind             TEXT NOT NULL DEFAULT 'rdv',
        location         TEXT,
        notes            TEXT,
        reminder_minutes INTEGER,
        recurrence       TEXT,
        notified_for     TEXT,
        created_at       TEXT NOT NULL,
        updated_at       TEXT NOT NULL,
        deleted_at       TEXT
    );
    CREATE INDEX idx_events_start ON events(start);
    "#,
    // v3 : connaissances : carnet de culture, liens entre pages, banque de thèmes.
    r#"
    -- Domaines et sous-domaines (parent_id), créés librement.
    CREATE TABLE domains (
        id         TEXT PRIMARY KEY,
        name       TEXT NOT NULL,
        parent_id  TEXT REFERENCES domains(id),
        sort_key   REAL NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL
    );
    -- Statuts des fiches, modifiables. `done` = sens « terminé » (toujours modifiable).
    CREATE TABLE statuses (
        id       TEXT PRIMARY KEY,
        name     TEXT NOT NULL,
        tone     TEXT NOT NULL DEFAULT 'neutral',
        done     INTEGER NOT NULL DEFAULT 0,
        sort_key REAL NOT NULL DEFAULT 0
    );
    -- Propriétés d'une fiche du carnet (la page elle-même est dans `pages`).
    -- Période facultative pour la frise : années (négatives = avant notre ère).
    CREATE TABLE culture_cards (
        page_id      TEXT PRIMARY KEY REFERENCES pages(id) ON DELETE CASCADE,
        domain_id    TEXT REFERENCES domains(id),
        format       TEXT NOT NULL DEFAULT 'focus',
        status_id    TEXT REFERENCES statuses(id),
        date         TEXT,
        period_start INTEGER,
        period_end   INTEGER,
        period_label TEXT
    );
    -- Fiches reliées explicitement (relation symétrique : a < b).
    CREATE TABLE page_relations (
        a          TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
        b          TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
        created_at TEXT NOT NULL,
        PRIMARY KEY (a, b)
    );
    -- Liens internes écrits dans le texte ([[…]]), recalculés à chaque enregistrement.
    CREATE TABLE page_links (
        source_id TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
        target_id TEXT NOT NULL,
        PRIMARY KEY (source_id, target_id)
    );
    CREATE INDEX idx_links_target ON page_links(target_id);

    -- Banque de thèmes : la réserve de curiosité.
    CREATE TABLE theme_categories (
        id         TEXT PRIMARY KEY,
        name       TEXT NOT NULL,
        emoji      TEXT,
        sort_key   REAL NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL
    );
    CREATE TABLE themes (
        id          TEXT PRIMARY KEY,
        title       TEXT NOT NULL,
        category_id TEXT REFERENCES theme_categories(id),
        format      TEXT,
        description TEXT,
        notes       TEXT,
        page_id     TEXT REFERENCES pages(id),
        explored_at TEXT,
        sort_key    REAL NOT NULL DEFAULT 0,
        created_at  TEXT NOT NULL,
        updated_at  TEXT NOT NULL,
        deleted_at  TEXT
    );
    CREATE INDEX idx_themes_cat ON themes(category_id, deleted_at);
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
