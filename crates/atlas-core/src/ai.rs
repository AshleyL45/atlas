//! Ce que l'IA a le droit de faire, ce qu'elle a fait, et comment l'annuler.
//!
//! Chaque écriture d'une IA (serveur MCP ou compte rendu collé) est rangée dans
//! `ai_actions` avec la liste des opérations qui la défont. « Annuler » rejoue
//! ces opérations à l'envers : rien n'est jamais perdu.

use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::actor::Actor;
use crate::error::{Error, Result};
use crate::learning::{Session, SessionPatch};
use crate::util::{new_id, now};
use crate::Atlas;

// ---------------------------------------------------------------- Permissions

/// Espaces que l'on peut ouvrir ou fermer à l'IA, avec leur réglage par défaut.
pub const AI_SPACES: &[(&str, &str, &str)] = &[
    ("anglais", "Anglais et apprentissages", "ecriture"),
    (
        "culture",
        "Carnet de culture et banque de thèmes",
        "ecriture",
    ),
    ("notes", "Notes personnelles", "lecture"),
    ("pensebete", "Pense-bête", "ecriture"),
    ("agenda", "Calendrier", "lecture"),
    (
        "quotidien",
        "Mon quotidien (actions du jour ; le petit mot reste toujours privé)",
        "aucun",
    ),
];

pub const ACCESS_LEVELS: &[&str] = &["aucun", "lecture", "ecriture"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    None,
    Read,
    Write,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiPermission {
    pub space: String,
    pub label: String,
    pub access: String,
}

/// Espace d'autorisation correspondant à l'espace d'une page.
/// Le journal intime (`journal`) n'est jamais accessible.
pub fn page_permission_space(page_space: &str) -> Option<&'static str> {
    match page_space {
        "cours" | "lecture" | "anglais" => Some("anglais"),
        "culture" => Some("culture"),
        "notes" => Some("notes"),
        "journal" => None,
        _ => Some("notes"),
    }
}

pub fn space_label(space: &str) -> &'static str {
    AI_SPACES
        .iter()
        .find(|(s, _, _)| *s == space)
        .map(|(_, l, _)| *l)
        .unwrap_or("cet espace")
}

impl Atlas {
    pub fn ai_permissions(&self) -> Result<Vec<AiPermission>> {
        let saved = self
            .setting("aiPermissions")?
            .unwrap_or(serde_json::Value::Null);
        Ok(AI_SPACES
            .iter()
            .map(|(space, label, default)| {
                let access = saved
                    .get(*space)
                    .and_then(|v| v.as_str())
                    .filter(|a| ACCESS_LEVELS.contains(a))
                    .unwrap_or(default)
                    .to_string();
                AiPermission {
                    space: space.to_string(),
                    label: label.to_string(),
                    access,
                }
            })
            .collect())
    }

    pub fn set_ai_permission(&self, space: &str, access: &str) -> Result<()> {
        if !AI_SPACES.iter().any(|(s, _, _)| *s == space) {
            return Err(Error::Invalid(format!("espace inconnu : {space}")));
        }
        if !ACCESS_LEVELS.contains(&access) {
            return Err(Error::Invalid(format!("niveau d'accès inconnu : {access}")));
        }
        let mut saved = self
            .setting("aiPermissions")?
            .unwrap_or_else(|| serde_json::json!({}));
        if !saved.is_object() {
            saved = serde_json::json!({});
        }
        saved[space] = serde_json::Value::String(access.to_string());
        self.set_setting("aiPermissions", &saved)
    }

    /// L'IA est-elle autorisée à utiliser Atlas ? (interrupteur général)
    pub fn ai_enabled(&self) -> Result<bool> {
        Ok(self
            .setting("aiEnabled")?
            .and_then(|v| v.as_bool())
            .unwrap_or(true))
    }

    pub fn ai_access(&self, space: &str) -> Result<Access> {
        if !self.ai_enabled()? {
            return Ok(Access::None);
        }
        let level = self
            .ai_permissions()?
            .into_iter()
            .find(|p| p.space == space)
            .map(|p| p.access)
            .unwrap_or_else(|| "aucun".into());
        Ok(match level.as_str() {
            "ecriture" => Access::Write,
            "lecture" => Access::Read,
            _ => Access::None,
        })
    }

    /// Erreur claire si l'accès demandé n'est pas accordé.
    pub fn require_ai(&self, space: &str, need: Access) -> Result<()> {
        let have = self.ai_access(space)?;
        if have >= need {
            return Ok(());
        }
        let what = if need == Access::Write {
            "modifier"
        } else {
            "lire"
        };
        Err(Error::Forbidden(format!(
            "Atlas ne permet pas à l'IA de {what} « {} ». La personne peut changer cela dans Atlas, Paramètres, Intelligence artificielle.",
            space_label(space)
        )))
    }
}

// ---------------------------------------------------------------- Journal

/// Une opération qui défait une partie d'une action de l'IA.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum UndoOp {
    DeleteSession {
        id: String,
    },
    RestoreSession {
        session: Box<Session>,
    },
    DeleteError {
        id: String,
    },
    RestoreError {
        id: String,
        count: i64,
        last_seen: String,
        resolved_at: Option<String>,
    },
    DeleteReviewNotion {
        id: String,
    },
    DeleteAssessment {
        id: String,
    },
    RestoreProposal {
        id: String,
        status: String,
        response: Option<String>,
    },
    DeleteCards {
        ids: Vec<String>,
    },
    DeleteDeck {
        id: String,
    },
    TrashPage {
        id: String,
    },
    RestoreVersion {
        version_id: String,
    },
    DeleteTheme {
        id: String,
    },
    DeleteInbox {
        id: String,
    },
    DeleteBook {
        id: String,
    },
    RestoreQueue {
        positions: Vec<(String, Option<f64>)>,
    },
    RestoreChapterStatus {
        page_id: String,
        status: String,
    },
    RestoreCourse {
        page_id: String,
        status: String,
        last_review: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiAction {
    pub id: String,
    pub at: String,
    pub actor: String,
    pub tool: String,
    pub summary: String,
    pub details: Vec<String>,
    pub undoable: bool,
    pub undone_at: Option<String>,
}

/// Ce qu'une action est en train de faire : détails lisibles et opérations inverses.
#[derive(Debug, Default)]
pub struct ActionLog {
    pub details: Vec<String>,
    pub undo: Vec<UndoOp>,
}

impl ActionLog {
    pub fn add(&mut self, detail: impl Into<String>, undo: Option<UndoOp>) {
        self.details.push(detail.into());
        if let Some(u) = undo {
            self.undo.push(u);
        }
    }
}

fn row_action(r: &rusqlite::Row) -> rusqlite::Result<AiAction> {
    let details: String = r.get(5)?;
    let undo: String = r.get(6)?;
    Ok(AiAction {
        id: r.get(0)?,
        at: r.get(1)?,
        actor: r.get(2)?,
        tool: r.get(3)?,
        summary: r.get(4)?,
        details: serde_json::from_str(&details).unwrap_or_default(),
        undoable: undo != "[]",
        undone_at: r.get(7)?,
    })
}

impl Atlas {
    pub fn record_ai_action(
        &self,
        actor: &Actor,
        tool: &str,
        summary: &str,
        log: ActionLog,
    ) -> Result<AiAction> {
        let id = new_id();
        self.conn().execute(
            "INSERT INTO ai_actions (id, at, actor, tool, summary, details, undo) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, now(), actor.as_str(), tool, summary, serde_json::to_string(&log.details)?, serde_json::to_string(&log.undo)?],
        )?;
        self.get_ai_action(&id)
    }

    pub fn get_ai_action(&self, id: &str) -> Result<AiAction> {
        self.conn()
            .query_row(
                "SELECT id, at, actor, tool, summary, details, undo, undone_at FROM ai_actions WHERE id = ?1",
                [id],
                row_action,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("action {id}")))
    }

    pub fn list_ai_actions(&self, limit: u32) -> Result<Vec<AiAction>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, at, actor, tool, summary, details, undo, undone_at FROM ai_actions ORDER BY at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], row_action)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Repère qui change dès que l'IA écrit ou qu'une action est annulée :
    /// l'interface s'en sert pour se rafraîchir.
    pub fn ai_marker(&self) -> Result<String> {
        Ok(self.conn().query_row(
            "SELECT COUNT(*) || '|' || COALESCE(MAX(at), '') || '|' || COUNT(undone_at) FROM ai_actions",
            [],
            |r| r.get(0),
        )?)
    }

    /// Annule une action de l'IA. Les opérations sont rejouées dans l'ordre
    /// inverse ; une opération devenue sans objet (élément déjà supprimé) est ignorée.
    pub fn undo_ai_action(&self, id: &str) -> Result<AiAction> {
        let (undo, undone): (String, Option<String>) = self
            .conn()
            .query_row(
                "SELECT undo, undone_at FROM ai_actions WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("action {id}")))?;
        if undone.is_some() {
            return Err(Error::Invalid("cette action est déjà annulée".into()));
        }
        let ops: Vec<UndoOp> = serde_json::from_str(&undo)?;
        for op in ops.into_iter().rev() {
            self.apply_undo(op)?;
        }
        self.conn().execute(
            "UPDATE ai_actions SET undone_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        self.get_ai_action(id)
    }

    fn apply_undo(&self, op: UndoOp) -> Result<()> {
        let me = Actor::User;
        let ignore_missing = |r: Result<()>| match r {
            Err(Error::NotFound(_)) => Ok(()),
            other => other,
        };
        match op {
            UndoOp::DeleteSession { id } => ignore_missing(self.delete_session(&id, &me))?,
            UndoOp::RestoreSession { session } => self.restore_session_row(&session)?,
            UndoOp::DeleteError { id } => {
                self.conn()
                    .execute("DELETE FROM error_log WHERE id = ?1", [id])?;
            }
            UndoOp::RestoreError {
                id,
                count,
                last_seen,
                resolved_at,
            } => {
                self.conn().execute(
                    "UPDATE error_log SET count = ?2, last_seen = ?3, resolved_at = ?4 WHERE id = ?1",
                    params![id, count, last_seen, resolved_at],
                )?;
            }
            UndoOp::DeleteReviewNotion { id } => {
                self.conn()
                    .execute("DELETE FROM review_notions WHERE id = ?1", [id])?;
            }
            UndoOp::DeleteAssessment { id } => {
                self.conn()
                    .execute("DELETE FROM assessments WHERE id = ?1", [id])?;
            }
            UndoOp::RestoreProposal {
                id,
                status,
                response,
            } => {
                ignore_missing(self.update_proposal(&id, Some(status), Some(response), None, &me))?
            }
            UndoOp::DeleteCards { ids } => {
                for id in ids {
                    ignore_missing(self.delete_flashcard(&id))?;
                }
            }
            UndoOp::DeleteDeck { id } => ignore_missing(self.delete_deck(&id))?,
            UndoOp::TrashPage { id } => ignore_missing(self.trash_page(&id, &me))?,
            UndoOp::RestoreVersion { version_id } => match self.restore_version(&version_id, &me) {
                Ok(_) | Err(Error::NotFound(_)) => {}
                Err(e) => return Err(e),
            },
            UndoOp::DeleteTheme { id } => ignore_missing(self.delete_theme(&id, &me))?,
            UndoOp::DeleteInbox { id } => ignore_missing(self.inbox_delete(&id, &me))?,
            UndoOp::DeleteBook { id } => ignore_missing(self.delete_book(&id))?,
            UndoOp::RestoreQueue { positions } => {
                let conn = self.conn();
                for (id, pos) in positions {
                    conn.execute(
                        "UPDATE sessions SET queue_pos = ?2 WHERE id = ?1",
                        params![id, pos],
                    )?;
                }
            }
            UndoOp::RestoreChapterStatus { page_id, status } => {
                ignore_missing(self.set_chapter_status(&page_id, &status))?
            }
            UndoOp::RestoreCourse {
                page_id,
                status,
                last_review,
            } => {
                self.conn().execute(
                    "UPDATE course_meta SET status = ?2, last_review = ?3 WHERE page_id = ?1",
                    params![page_id, status, last_review],
                )?;
            }
        }
        Ok(())
    }

    /// Remet une séance exactement dans l'état enregistré.
    fn restore_session_row(&self, s: &Session) -> Result<()> {
        self.conn().execute(
            "UPDATE sessions SET title = ?2, kind = ?3, status = ?4, queue_pos = ?5, date = ?6, duration_min = ?7,
               objective = ?8, content = ?9, notions = ?10, exercises = ?11, answers = ?12, errors = ?13, corrections = ?14,
               strengths = ?15, difficulties = ?16, appreciation = ?17, grade = ?18, understanding = ?19, to_review = ?20,
               recommendations = ?21, pronunciation = ?22, done_at = ?23, updated_at = ?24, deleted_at = NULL
             WHERE id = ?1",
            params![
                s.id, s.title, s.kind, s.status, s.queue_pos, s.date, s.duration_min, s.objective, s.content, s.notions,
                s.exercises, s.answers, s.errors, s.corrections, s.strengths, s.difficulties, s.appreciation, s.grade,
                s.understanding, s.to_review, s.recommendations, s.pronunciation, s.done_at, now()
            ],
        )?;
        Ok(())
    }

    /// Dernière version enregistrée d'une page (celle d'avant une modification par l'IA).
    pub(crate) fn latest_version_id(&self, page_id: &str) -> Result<Option<String>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT id FROM page_versions WHERE page_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1",
                [page_id],
                |r| r.get(0),
            )
            .optional()?)
    }
}

// ---------------------------------------------------------------- Compte rendu de séance

/// Compte rendu d'une séance, tel qu'une IA le transmet (outil MCP ou bloc
/// collé). Les rubriques du compte rendu peuvent être dans `report` ou
/// directement au premier niveau.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionReport {
    /// Séance prévue que l'on vient de faire (sinon une nouvelle séance est créée).
    pub session_id: Option<String>,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub date: Option<String>,
    pub duration_min: Option<i64>,
    #[serde(default)]
    pub report: BTreeMap<String, String>,
    #[serde(default)]
    pub errors: Vec<ErrorInput>,
    #[serde(default)]
    pub review_notions: Vec<String>,
    pub deck_name: Option<String>,
    #[serde(default)]
    pub flashcards: Vec<CardInput>,
    #[serde(default)]
    pub levels: Vec<LevelInput>,
    #[serde(default)]
    pub next_sessions: Vec<PlannedSession>,
    #[serde(default)]
    pub proposals: Vec<ProposalAnswer>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInput {
    #[serde(default)]
    pub notion: String,
    pub wrong: String,
    pub correct: String,
    pub explanation: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardInput {
    pub front: String,
    pub back: String,
    pub example: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelInput {
    pub skill: String,
    pub level: String,
    pub justification: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedSession {
    pub title: String,
    pub kind: Option<String>,
    pub objective: Option<String>,
    /// `true` pour placer la séance en tête du programme.
    #[serde(default)]
    pub first: bool,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalAnswer {
    pub id: String,
    pub status: String,
    pub response: Option<String>,
}

/// Rubriques texte d'une séance (noms tels qu'attendus dans le JSON).
pub const REPORT_FIELDS: &[(&str, &str)] = &[
    ("objective", "objectif"),
    ("content", "déroulé de la séance"),
    ("notions", "notions abordées"),
    ("exercises", "exercices donnés"),
    ("answers", "réponses de l'élève"),
    ("errors", "erreurs relevées (texte libre)"),
    ("corrections", "corrections"),
    ("strengths", "points forts"),
    ("difficulties", "difficultés"),
    ("appreciation", "appréciation bienveillante"),
    ("grade", "note indicative"),
    ("understanding", "niveau de compréhension"),
    ("toReview", "à revoir"),
    ("recommendations", "recommandations pour la suite"),
    ("pronunciation", "prononciation"),
];

impl SessionReport {
    /// Rubriques texte réunies (`report` et premier niveau).
    pub fn texts(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (key, _) in REPORT_FIELDS {
            let snake = key.replace("toReview", "to_review");
            let v = self
                .report
                .get(*key)
                .or_else(|| self.report.get(&snake))
                .cloned()
                .or_else(|| {
                    self.extra
                        .get(*key)
                        .or_else(|| self.extra.get(&snake))
                        .and_then(|v| v.as_str().map(String::from))
                });
            if let Some(v) = v.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
                out.insert(key.to_string(), v);
            }
        }
        out
    }

    /// Ce qui serait enregistré, en phrases (aperçu avant import).
    pub fn preview(&self, atlas: &Atlas) -> Result<Vec<String>> {
        let mut out = vec![];
        let title = match &self.session_id {
            Some(id) => atlas
                .get_session(id)
                .map(|s| s.title)
                .unwrap_or_else(|_| self.title.clone().unwrap_or_default()),
            None => self.title.clone().unwrap_or_else(|| "Séance".into()),
        };
        let texts = self.texts();
        out.push(format!(
            "Compte rendu « {} »{} : {} rubrique{}",
            title,
            self.date
                .as_ref()
                .map(|d| format!(" du {d}"))
                .unwrap_or_default(),
            texts.len(),
            if texts.len() > 1 { "s" } else { "" }
        ));
        if !self.errors.is_empty() {
            out.push(format!("{} erreur(s) dans le journal", self.errors.len()));
        }
        if !self.review_notions.is_empty() {
            out.push(format!("{} notion(s) à revoir", self.review_notions.len()));
        }
        if !self.flashcards.is_empty() {
            out.push(format!("{} flashcard(s)", self.flashcards.len()));
        }
        for l in &self.levels {
            out.push(format!(
                "Niveau {} : {}",
                crate::learning::skill_label(&l.skill),
                l.level
            ));
        }
        if !self.next_sessions.is_empty() {
            out.push(format!(
                "{} séance(s) ajoutée(s) au programme",
                self.next_sessions.len()
            ));
        }
        if !self.proposals.is_empty() {
            out.push(format!(
                "{} réponse(s) à vos propositions",
                self.proposals.len()
            ));
        }
        Ok(out)
    }
}

/// Lit un compte rendu collé : bloc ```atlas … ```, bloc ```json … ``` ou JSON brut.
pub fn parse_report_text(text: &str) -> Result<SessionReport> {
    let body = ["```atlas", "```json", "```"]
        .iter()
        .find_map(|fence| {
            let start = text.find(fence)? + fence.len();
            let end = text[start..].find("```")? + start;
            Some(text[start..end].trim().to_string())
        })
        .filter(|b| b.starts_with('{'))
        .or_else(|| {
            let a = text.find('{')?;
            let b = text.rfind('}')?;
            (b > a).then(|| text[a..=b].to_string())
        })
        .ok_or_else(|| {
            Error::Invalid(
                "aucun compte rendu trouvé : collez le bloc qui commence par ```atlas".into(),
            )
        })?;
    serde_json::from_str(&body)
        .map_err(|e| Error::Invalid(format!("le compte rendu est mal formé ({e})")))
}

impl Atlas {
    /// Enregistre tout un compte rendu de séance en une fois, et le range dans
    /// le journal de l'IA avec de quoi l'annuler.
    pub fn apply_session_report(
        &self,
        subject_id: &str,
        r: SessionReport,
        actor: &Actor,
        tool: &str,
    ) -> Result<AiAction> {
        let mut log = ActionLog::default();
        let texts = self.texts_patch(&r);

        // 1. La séance elle-même.
        let session = match r.session_id.as_deref().map(|id| self.get_session(id)) {
            Some(Ok(before)) => {
                let mut patch = texts;
                patch.status = Some("faite".into());
                if let Some(d) = &r.date {
                    patch.date = Some(Some(d.clone()));
                }
                let s = self.update_session(&before.id, patch, actor)?;
                log.add(
                    format!("Compte rendu de « {} »", s.title),
                    Some(UndoOp::RestoreSession {
                        session: Box::new(before),
                    }),
                );
                s
            }
            Some(Err(e)) => return Err(e),
            None => {
                let title = r
                    .title
                    .clone()
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| {
                        format!(
                            "Séance du {}",
                            r.date.clone().unwrap_or_else(crate::learning::today)
                        )
                    });
                let mut patch = texts;
                patch.title = Some(title);
                let created = self.create_session(subject_id, patch, actor)?;
                log.add(
                    format!("Nouvelle séance « {} »", created.title),
                    Some(UndoOp::DeleteSession {
                        id: created.id.clone(),
                    }),
                );
                self.update_session(
                    &created.id,
                    SessionPatch {
                        status: Some("faite".into()),
                        date: r.date.clone().map(Some),
                        ..Default::default()
                    },
                    actor,
                )?
            }
        };

        self.apply_extras(subject_id, Some(&session.id), &r, actor, &mut log)?;
        self.record_ai_action(
            actor,
            tool,
            &format!("Compte rendu : {}", session.title),
            log,
        )
    }

    fn texts_patch(&self, r: &SessionReport) -> SessionPatch {
        let mut patch = SessionPatch {
            kind: r.kind.clone(),
            ..Default::default()
        };
        if let Some(m) = r.duration_min {
            patch.duration_min = Some(Some(m));
        }
        for (k, v) in r.texts() {
            patch.texts.insert(k, Some(v));
        }
        patch
    }

    /// Erreurs, notions, flashcards, niveaux, prochaines séances, propositions.
    pub(crate) fn apply_extras(
        &self,
        subject_id: &str,
        session_id: Option<&str>,
        r: &SessionReport,
        actor: &Actor,
        log: &mut ActionLog,
    ) -> Result<()> {
        if !r.errors.is_empty() {
            let before = self.list_errors(subject_id, true)?;
            for e in &r.errors {
                let notion = if e.notion.trim().is_empty() {
                    "Divers"
                } else {
                    e.notion.trim()
                };
                let saved = self.add_error(
                    subject_id,
                    notion,
                    &e.wrong,
                    &e.correct,
                    e.explanation.clone(),
                    session_id.map(String::from),
                    actor,
                )?;
                let undo = match before.iter().find(|b| b.id == saved.id) {
                    Some(b) => UndoOp::RestoreError {
                        id: b.id.clone(),
                        count: b.count,
                        last_seen: b.last_seen.clone(),
                        resolved_at: b.resolved_at.clone(),
                    },
                    None => UndoOp::DeleteError {
                        id: saved.id.clone(),
                    },
                };
                log.add(
                    format!("Erreur : « {} » devient « {} »", saved.wrong, saved.correct),
                    Some(undo),
                );
            }
        }
        for n in &r.review_notions {
            if let Some(id) = self.add_review_notion(subject_id, n)? {
                log.add(
                    format!("À revoir : {n}"),
                    Some(UndoOp::DeleteReviewNotion { id }),
                );
            }
        }
        if !r.flashcards.is_empty() {
            let name = r
                .deck_name
                .clone()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| {
                    session_id
                        .and_then(|id| self.get_session(id).ok())
                        .map(|s| s.title)
                        .unwrap_or_else(|| "Vocabulaire".into())
                });
            let (deck, created) = match self
                .list_decks(None)?
                .into_iter()
                .find(|d| crate::culture::norm(&d.name) == crate::culture::norm(&name))
            {
                Some(d) => (d, false),
                None => (
                    self.create_deck(&name, Some(subject_id.to_string()), None)?,
                    true,
                ),
            };
            let mut ids = vec![];
            for c in &r.flashcards {
                if c.front.trim().is_empty() || c.back.trim().is_empty() {
                    continue;
                }
                ids.push(
                    self.add_flashcard(&deck.id, &c.front, &c.back, c.example.clone(), actor)?
                        .id,
                );
            }
            let undo = if created {
                UndoOp::DeleteDeck {
                    id: deck.id.clone(),
                }
            } else {
                UndoOp::DeleteCards { ids: ids.clone() }
            };
            log.add(
                format!("{} flashcard(s) dans « {} »", ids.len(), deck.name),
                Some(undo),
            );
        }
        for l in &r.levels {
            let a = self.add_assessment(
                subject_id,
                &l.skill,
                &l.level,
                &l.justification,
                None,
                session_id.map(String::from),
                actor,
            )?;
            log.add(
                format!(
                    "Niveau {} : {}",
                    crate::learning::skill_label(&a.skill),
                    a.level
                ),
                Some(UndoOp::DeleteAssessment { id: a.id }),
            );
        }
        for p in &r.next_sessions {
            let mut patch = SessionPatch {
                title: Some(p.title.clone()),
                kind: p.kind.clone(),
                ..Default::default()
            };
            if let Some(o) = &p.objective {
                patch.texts.insert("objective".into(), Some(o.clone()));
            }
            let s = self.create_session(subject_id, patch, actor)?;
            if p.first {
                let min: f64 = self.conn().query_row(
                    "SELECT COALESCE(MIN(queue_pos), 1) FROM sessions WHERE subject_id = ?1 AND status = 'prevue' AND deleted_at IS NULL",
                    [subject_id],
                    |row| row.get(0),
                )?;
                self.conn().execute(
                    "UPDATE sessions SET queue_pos = ?2 WHERE id = ?1",
                    params![s.id, min - 1.0],
                )?;
            }
            log.add(
                format!("Au programme : « {} »", s.title),
                Some(UndoOp::DeleteSession { id: s.id }),
            );
        }
        for p in &r.proposals {
            let before = self
                .list_proposals(subject_id)?
                .into_iter()
                .find(|x| x.id == p.id)
                .ok_or_else(|| Error::NotFound(format!("proposition {}", p.id)))?;
            self.update_proposal(
                &p.id,
                Some(p.status.clone()),
                Some(p.response.clone()),
                None,
                actor,
            )?;
            log.add(
                format!("Proposition « {} » : {}", before.text, p.status),
                Some(UndoOp::RestoreProposal {
                    id: before.id,
                    status: before.status,
                    response: before.response,
                }),
            );
        }
        Ok(())
    }
}

/// Explication du format de compte rendu, pour une IA (copier-coller).
pub fn report_format_help() -> String {
    let fields: Vec<String> = REPORT_FIELDS
        .iter()
        .map(|(k, l)| format!("\"{k}\" ({l})"))
        .collect();
    format!(
        "À la fin de la séance, donne le compte rendu dans un seul bloc de code qui commence par ```atlas et contient un objet JSON. \
Champs possibles (tous facultatifs sauf le titre) : \"title\", \"date\" (AAAA-MM-JJ), \"kind\" (apprentissage, consolidation, expression, revision, lecture, autre), \
\"durationMin\", \"sessionId\" (si la séance faisait partie du programme), et les rubriques : {}. \
Listes : \"errors\" [{{\"notion\", \"wrong\", \"correct\", \"explanation\"}}], \"reviewNotions\" [texte], \"flashcards\" [{{\"front\" (anglais), \"back\" (français), \"example\"}}] avec \"deckName\", \
\"levels\" [{{\"skill\", \"level\" (A1 à C2), \"justification\"}}] seulement si une évaluation est vraiment justifiée, \"nextSessions\" [{{\"title\", \"kind\", \"objective\", \"first\"}}], \
\"proposals\" [{{\"id\", \"status\" (prevue, integree, ecartee), \"response\"}}]. Compétences : comprehension_ecrite, comprehension_orale, expression_ecrite, expression_orale, grammaire, vocabulaire, fluidite, construction. \
N'utilise jamais de tiret cadratin.",
        fields.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> (tempfile::TempDir, Atlas) {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.seed_subjects().unwrap();
        (d, a)
    }

    #[test]
    fn permissions_default_and_change() {
        let (_d, a) = atlas();
        assert_eq!(a.ai_access("anglais").unwrap(), Access::Write);
        assert_eq!(a.ai_access("quotidien").unwrap(), Access::None);
        assert!(a.require_ai("notes", Access::Write).is_err());
        a.set_ai_permission("anglais", "lecture").unwrap();
        assert!(a.require_ai("anglais", Access::Write).is_err());
        assert!(a.require_ai("anglais", Access::Read).is_ok());
        assert!(
            a.set_ai_permission("journal", "ecriture").is_err(),
            "le journal intime n'est pas réglable"
        );
        assert_eq!(page_permission_space("journal"), None);
    }

    #[test]
    fn session_report_is_applied_and_undone() {
        let (_d, a) = atlas();
        let en = a.english().unwrap();
        let ai = Actor::Ai("claude".into());
        let planned = a
            .create_session(
                &en.id,
                SessionPatch {
                    title: Some("Les modaux".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let existing = a
            .add_error(
                &en.id,
                "Prépositions",
                "depend of",
                "depend on",
                None,
                None,
                &Actor::User,
            )
            .unwrap();
        let text = format!(
            "Voici le compte rendu :\n```atlas\n{{\"sessionId\": \"{}\", \"date\": \"2026-12-01\", \"appreciation\": \"Très bonne séance.\",
              \"report\": {{\"strengths\": \"Bonne fluidité\"}},
              \"errors\": [{{\"notion\": \"Prépositions\", \"wrong\": \"depend of\", \"correct\": \"depend on\"}}, {{\"notion\": \"Temps\", \"wrong\": \"I have seen him yesterday\", \"correct\": \"I saw him yesterday\"}}],
              \"reviewNotions\": [\"Present perfect\"],
              \"flashcards\": [{{\"front\": \"to stumble upon\", \"back\": \"tomber sur\"}}], \"deckName\": \"Séance modaux\",
              \"levels\": [{{\"skill\": \"grammaire\", \"level\": \"B1\", \"justification\": \"Emploi correct des modaux à l'oral.\"}}],
              \"nextSessions\": [{{\"title\": \"Present perfect\", \"kind\": \"consolidation\", \"first\": true}}]}}\n```",
            planned.id
        );
        let r = parse_report_text(&text).unwrap();
        assert_eq!(r.texts().len(), 2);
        assert!(r.preview(&a).unwrap()[0].contains("Les modaux"));
        let action = a.apply_session_report(&en.id, r, &ai, "import").unwrap();
        assert!(action.undoable);
        let s = a.get_session(&planned.id).unwrap();
        assert_eq!(
            (s.status.as_str(), s.appreciation.as_deref()),
            ("faite", Some("Très bonne séance."))
        );
        assert_eq!(a.list_errors(&en.id, true).unwrap().len(), 2);
        assert_eq!(
            a.list_errors(&en.id, true)
                .unwrap()
                .iter()
                .find(|e| e.id == existing.id)
                .unwrap()
                .count,
            2
        );
        assert_eq!(
            a.upcoming_sessions(&en.id).unwrap()[0].title,
            "Present perfect",
            "placée en tête"
        );
        assert_eq!(a.list_assessments(&en.id).unwrap().len(), 1);
        assert_ne!(a.ai_marker().unwrap(), "0||0");

        let undone = a.undo_ai_action(&action.id).unwrap();
        assert!(undone.undone_at.is_some());
        let s = a.get_session(&planned.id).unwrap();
        assert_eq!(
            (s.status.as_str(), s.appreciation.as_deref()),
            ("prevue", None),
            "séance remise en l'état"
        );
        let errs = a.list_errors(&en.id, true).unwrap();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].count, 1, "le compteur revient à sa valeur");
        assert!(a.list_review_notions(&en.id).unwrap().is_empty());
        assert!(a.list_decks(None).unwrap().is_empty());
        assert!(a.list_assessments(&en.id).unwrap().is_empty());
        assert_eq!(a.upcoming_sessions(&en.id).unwrap().len(), 1);
        assert!(a.undo_ai_action(&action.id).is_err(), "pas deux fois");
    }

    #[test]
    fn report_parse_errors_are_clear() {
        assert!(parse_report_text("bonjour").is_err());
        assert!(parse_report_text("```atlas\n{pas du json}\n```").is_err());
        assert!(report_format_help().contains("```atlas"));
        assert!(!report_format_help().contains('—'));
    }
}
