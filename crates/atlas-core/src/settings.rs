//! Réglages de l'application (thème, couleur d'accent, préférences…),
//! stockés sous forme clé → valeur JSON.

use std::collections::BTreeMap;

use rusqlite::params;

use crate::util::now;
use crate::{Atlas, Error, Result};

impl Atlas {
    pub fn settings(&self) -> Result<BTreeMap<String, serde_json::Value>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (k, v) = row?;
            out.insert(
                k,
                serde_json::from_str(&v).unwrap_or(serde_json::Value::Null),
            );
        }
        Ok(out)
    }

    pub fn setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        Ok(self.settings()?.remove(key))
    }

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        if key.is_empty() || key.len() > 64 {
            return Err(Error::Invalid("nom de réglage".into()));
        }
        let conn = self.conn();
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value.to_string(), now()],
        )?;
        Ok(())
    }
}
