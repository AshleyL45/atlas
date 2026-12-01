use serde::{Deserialize, Serialize};

/// Qui effectue une modification. Sert au journal des modifications
/// (et donc à l'annulation des changements faits par une IA).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "name")]
pub enum Actor {
    /// La personne, depuis l'interface.
    User,
    /// Une intelligence artificielle, identifiée par son nom (ex. « claude »).
    Ai(String),
    /// L'application elle-même (import, migration…).
    System,
}

impl Actor {
    pub fn as_str(&self) -> String {
        match self {
            Actor::User => "user".into(),
            Actor::Ai(name) => format!("ai:{name}"),
            Actor::System => "system".into(),
        }
    }
}
