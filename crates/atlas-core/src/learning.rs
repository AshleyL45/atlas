//! Apprentissages : matières, cours et fiches, séances, programme,
//! propositions, journal d'erreurs, bloc-notes, notions à revoir, niveau,
//! et le contexte pédagogique transmis à l'IA au début d'une séance.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::culture::norm;
use crate::pages::{log, NewPage};
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

pub const COURSE_SPACE: &str = "cours";
pub const COURSE_KINDS: &[&str] = &["dossier", "cours", "fiche", "vocabulaire", "exercice"];
pub const COURSE_STATUSES: &[&str] = &["a_apprendre", "en_cours", "a_revoir", "acquis"];
pub const SESSION_KINDS: &[&str] = &[
    "apprentissage",
    "consolidation",
    "expression",
    "revision",
    "lecture",
    "autre",
];
pub const SESSION_STATUSES: &[&str] = &["prevue", "faite", "annulee"];
pub const PROPOSAL_STATUSES: &[&str] = &["en_attente", "prevue", "integree", "ecartee"];
pub const LEVELS: &[&str] = &["A1", "A2", "B1", "B2", "C1", "C2"];
/// Libellé français d'une compétence.
pub fn skill_label(skill: &str) -> &str {
    SKILLS
        .iter()
        .find(|(k, _)| *k == skill)
        .map(|(_, l)| *l)
        .unwrap_or(skill)
}

pub const SKILLS: &[(&str, &str)] = &[
    ("comprehension_ecrite", "Compréhension écrite"),
    ("comprehension_orale", "Compréhension orale"),
    ("expression_ecrite", "Expression écrite"),
    ("expression_orale", "Expression orale"),
    ("grammaire", "Grammaire"),
    ("vocabulaire", "Vocabulaire"),
    ("fluidite", "Fluidité"),
    ("construction", "Construction des phrases"),
];

/// Charte pédagogique par défaut, modifiable par la personne.
pub const DEFAULT_CHARTER: &str = "Ton bienveillant, encourageant, jamais culpabilisant.
Les appréciations sont argumentées, jamais réduites à une note.
Aucun progrès ni changement de niveau sans justification datée.
Si je fais une pause, on reprend simplement là où on s'est arrêté, sans rattrapage.
Routine en trois temps : un cours d'apprentissage (une notion précise, expliquée puis pratiquée progressivement), un cours de consolidation (réutiliser, vérifier les acquis, approfondir les difficultés), une séance d'expression (conversation libre sur des sujets concrets ; les difficultés orientent les cours suivants).
Au début de chaque séance : lire le bloc-notes, les derniers comptes rendus, le journal d'erreurs, mes propositions et le programme, puis adapter l'objectif si besoin.
À la fin : compte rendu complet, points forts, difficultés, notions à revoir, mise à jour des cours utiles, et adaptation des prochaines séances.
Le micro peut produire de fausses erreurs de transcription : ne pas les compter comme des erreurs d'anglais.";

/// Modèle d'une page de cours, selon son type. Les tableaux de vocabulaire
/// (mot, sens, exemple) deviennent des flashcards.
pub fn course_skeleton(kind: &str) -> Option<serde_json::Value> {
    use serde_json::json;
    let h = |l: u8, t: &str| json!({"type": "heading", "attrs": {"level": l}, "content": [{"type": "text", "text": t}]});
    let p = |t: &str| json!({"type": "paragraph", "content": [{"type": "text", "text": t, "marks": [{"type": "italic"}]}]});
    let cell = |k: &str, t: &str| {
        json!({"type": k, "attrs": {"colspan": 1, "rowspan": 1, "colwidth": null}, "content": [
        if t.is_empty() { json!({"type": "paragraph"}) } else { json!({"type": "paragraph", "content": [{"type": "text", "text": t}]}) }]})
    };
    let table = |cols: &[&str]| {
        json!({"type": "table", "content": [
            {"type": "tableRow", "content": cols.iter().map(|c| cell("tableHeader", c)).collect::<Vec<_>>()},
            {"type": "tableRow", "content": cols.iter().map(|_| cell("tableCell", "")).collect::<Vec<_>>()},
        ]})
    };
    let callout = |variant: &str, t: &str| json!({"type": "callout", "attrs": {"variant": variant}, "content": [{"type": "paragraph", "content": [{"type": "text", "text": t}]}]});
    let bullets = json!({"type": "bulletList", "content": [{"type": "listItem", "content": [{"type": "paragraph"}]}]});
    let doc = match kind {
        "cours" => json!({"type": "doc", "content": [
            p("En une phrase : à quoi sert cette notion ?"),
            h(2, "Explication"), {"type": "paragraph"},
            h(2, "Construction"), bullets.clone(),
            h(2, "Exemples"), table(&["Anglais", "Français"]),
            h(2, "Vocabulaire"), table(&["Mot", "Sens", "Exemple"]),
            h(2, "Pièges fréquents"), bullets.clone(),
            callout("info", "Ce que je retiens"),
            h(2, "Exercices"), {"type": "taskList", "content": [{"type": "taskItem", "attrs": {"checked": false}, "content": [{"type": "paragraph"}]}]},
        ]}),
        "fiche" => json!({"type": "doc", "content": [
            p("La règle en bref."),
            h(2, "À retenir"), bullets.clone(),
            h(2, "Exemples"), table(&["Anglais", "Français"]),
            callout("warning", "Attention à"),
        ]}),
        "vocabulaire" => json!({"type": "doc", "content": [
            p("Thème de cette liste."),
            h(2, "Vocabulaire"), table(&["Mot", "Sens", "Exemple"]),
            h(2, "Expressions"), table(&["Expression", "Sens", "Exemple"]),
        ]}),
        _ => return None,
    };
    Some(doc)
}

fn check(value: &str, allowed: &[&str], what: &str) -> Result<()> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(Error::Invalid(format!("{what} « {value} »")))
    }
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

// ---------------------------------------------------------------- Types

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub is_language: bool,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Course {
    pub page_id: String,
    pub subject_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub last_review: Option<String>,
    pub excerpt: String,
    pub updated_at: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCourse {
    pub subject_id: String,
    pub title: String,
    pub kind: Option<String>,
    pub parent_id: Option<String>,
    pub content: Option<serde_json::Value>,
    pub content_text: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoursePatch {
    pub kind: Option<String>,
    pub status: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub last_review: Option<Option<String>>,
    pub subject_id: Option<String>,
}

/// Une séance (prévue ou faite) et son compte rendu.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub subject_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    pub queue_pos: Option<f64>,
    pub date: Option<String>,
    pub duration_min: Option<i64>,
    pub objective: Option<String>,
    pub content: Option<String>,
    pub notions: Option<String>,
    pub exercises: Option<String>,
    pub answers: Option<String>,
    pub errors: Option<String>,
    pub corrections: Option<String>,
    pub strengths: Option<String>,
    pub difficulties: Option<String>,
    pub appreciation: Option<String>,
    pub grade: Option<String>,
    pub understanding: Option<String>,
    pub to_review: Option<String>,
    pub recommendations: Option<String>,
    pub pronunciation: Option<String>,
    #[serde(default)]
    pub created_by: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    pub done_at: Option<String>,
}

/// Champs texte d'une séance, dans l'ordre des colonnes.
const SESSION_TEXT: &[&str] = &[
    "objective",
    "content",
    "notions",
    "exercises",
    "answers",
    "errors",
    "corrections",
    "strengths",
    "difficulties",
    "appreciation",
    "grade",
    "understanding",
    "to_review",
    "recommendations",
    "pronunciation",
];

/// Modification partielle d'une séance : seuls les champs présents changent.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPatch {
    pub title: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub date: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub duration_min: Option<Option<i64>>,
    #[serde(flatten)]
    pub texts: std::collections::BTreeMap<String, Option<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String,
    pub text: String,
    pub status: String,
    pub response: Option<String>,
    pub session_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorEntry {
    pub id: String,
    pub notion: String,
    pub wrong: String,
    pub correct: String,
    pub explanation: Option<String>,
    pub count: i64,
    pub last_seen: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NoteItem {
    pub id: String,
    pub kind: Option<String>,
    pub text: String,
    pub done_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewNotion {
    pub id: String,
    pub notion: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub id: String,
    pub skill: String,
    pub level: String,
    pub justification: String,
    pub assessed_by: String,
    pub date: String,
    pub session_id: Option<String>,
}

/// Tout ce que l'IA doit savoir au début d'une séance, en une seule fois.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningContext {
    pub subject: Subject,
    pub today: String,
    pub charter: String,
    pub rhythm_per_week: i64,
    pub notepad: Vec<NoteItem>,
    pub proposals: Vec<Proposal>,
    pub next_sessions: Vec<Session>,
    pub recent_sessions: Vec<Session>,
    pub errors: Vec<ErrorEntry>,
    pub review_notions: Vec<ReviewNotion>,
    pub levels: Vec<Assessment>,
    pub untested_skills: Vec<String>,
    pub courses: Vec<Course>,
    pub current_reading: Option<String>,
}

// ---------------------------------------------------------------- Lecture des lignes

const SESSION_COLS: &str = "id, subject_id, title, kind, status, queue_pos, date, duration_min, objective, content, notions, exercises, answers,
    errors, corrections, strengths, difficulties, appreciation, grade, understanding, to_review, recommendations, pronunciation,
    created_by, created_at, updated_at, done_at";

fn row_session(r: &rusqlite::Row) -> rusqlite::Result<Session> {
    Ok(Session {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        title: r.get(2)?,
        kind: r.get(3)?,
        status: r.get(4)?,
        queue_pos: r.get(5)?,
        date: r.get(6)?,
        duration_min: r.get(7)?,
        objective: r.get(8)?,
        content: r.get(9)?,
        notions: r.get(10)?,
        exercises: r.get(11)?,
        answers: r.get(12)?,
        errors: r.get(13)?,
        corrections: r.get(14)?,
        strengths: r.get(15)?,
        difficulties: r.get(16)?,
        appreciation: r.get(17)?,
        grade: r.get(18)?,
        understanding: r.get(19)?,
        to_review: r.get(20)?,
        recommendations: r.get(21)?,
        pronunciation: r.get(22)?,
        created_by: r.get(23)?,
        created_at: r.get(24)?,
        updated_at: r.get(25)?,
        done_at: r.get(26)?,
    })
}

const COURSE_SELECT: &str = "SELECT p.id, m.subject_id, p.parent_id, p.title, m.kind, m.status, m.last_review, p.content_text, p.updated_at
    FROM course_meta m JOIN pages p ON p.id = m.page_id";

fn row_course(r: &rusqlite::Row) -> rusqlite::Result<Course> {
    let text: String = r.get(7)?;
    Ok(Course {
        page_id: r.get(0)?,
        subject_id: r.get(1)?,
        parent_id: r.get(2)?,
        title: r.get(3)?,
        kind: r.get(4)?,
        status: r.get(5)?,
        last_review: r.get(6)?,
        excerpt: text
            .split_whitespace()
            .take(30)
            .collect::<Vec<_>>()
            .join(" "),
        updated_at: r.get(8)?,
    })
}

impl Atlas {
    // ------------------------------------------------------------ Matières

    pub fn seed_subjects(&self) -> Result<()> {
        if self.setting("subjectsSeeded")?.is_some() {
            return Ok(());
        }
        let n: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM subjects", [], |r| r.get(0))?;
        if n == 0 {
            self.conn().execute(
                "INSERT INTO subjects (id, name, icon, is_language, sort_key, created_at) VALUES (?1, 'Anglais', 'languages', 1, 0, ?2)",
                params![new_id(), now()],
            )?;
        }
        self.set_setting("subjectsSeeded", &serde_json::Value::Bool(true))
    }

    pub fn list_subjects(&self, include_archived: bool) -> Result<Vec<Subject>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, name, icon, is_language, archived_at FROM subjects WHERE (?1 OR archived_at IS NULL) ORDER BY sort_key, created_at",
        )?;
        let rows = stmt.query_map([include_archived], |r| {
            Ok(Subject {
                id: r.get(0)?,
                name: r.get(1)?,
                icon: r.get(2)?,
                is_language: r.get(3)?,
                archived_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// La matière « Anglais ».
    pub fn english(&self) -> Result<Subject> {
        self.list_subjects(true)?
            .into_iter()
            .find(|s| s.is_language && norm(&s.name) == "anglais")
            .ok_or_else(|| Error::NotFound("matière Anglais".into()))
    }

    pub fn create_subject(&self, name: &str, icon: Option<String>) -> Result<Subject> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("nom de la matière".into()));
        }
        let conn = self.conn();
        let max: f64 =
            conn.query_row("SELECT COALESCE(MAX(sort_key), 0) FROM subjects", [], |r| {
                r.get(0)
            })?;
        let id = new_id();
        conn.execute(
            "INSERT INTO subjects (id, name, icon, sort_key, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, icon, max + 1.0, now()],
        )?;
        Ok(Subject {
            id,
            name: name.into(),
            icon,
            is_language: false,
            archived_at: None,
        })
    }

    pub fn update_subject(
        &self,
        id: &str,
        name: Option<String>,
        icon: Option<Option<String>>,
        archived: Option<bool>,
    ) -> Result<()> {
        let conn = self.conn();
        if let Some(n) = clean(name) {
            conn.execute(
                "UPDATE subjects SET name = ?2 WHERE id = ?1",
                params![id, n],
            )?;
        }
        if let Some(i) = icon {
            conn.execute(
                "UPDATE subjects SET icon = ?2 WHERE id = ?1",
                params![id, i],
            )?;
        }
        if let Some(a) = archived {
            conn.execute(
                "UPDATE subjects SET archived_at = ?2 WHERE id = ?1",
                params![id, if a { Some(now()) } else { None }],
            )?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ Cours et fiches

    pub fn create_course(&self, new: NewCourse, actor: &Actor) -> Result<Course> {
        let kind = new.kind.unwrap_or_else(|| "cours".into());
        check(&kind, COURSE_KINDS, "type")?;
        let content = new.content.or_else(|| course_skeleton(&kind));
        let page = self.create_page(
            NewPage {
                space: COURSE_SPACE.into(),
                parent_id: new.parent_id,
                title: Some(new.title.trim().to_string()),
                content_text: new
                    .content_text
                    .or_else(|| content.as_ref().map(crate::pages::doc_text)),
                content,
                ..Default::default()
            },
            actor,
        )?;
        {
            let conn = self.conn();
            let max: f64 = conn.query_row(
                "SELECT COALESCE(MAX(sort_key), 0) FROM course_meta",
                [],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO course_meta (page_id, subject_id, kind, sort_key) VALUES (?1, ?2, ?3, ?4)",
                params![page.id, new.subject_id, kind, max + 1.0],
            )?;
        }
        self.get_course(&page.id)
    }

    pub fn get_course(&self, page_id: &str) -> Result<Course> {
        let conn = self.conn();
        conn.query_row(
            &format!("{COURSE_SELECT} WHERE m.page_id = ?1"),
            [page_id],
            row_course,
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("cours {page_id}")))
    }

    pub fn list_courses(&self, subject_id: &str) -> Result<Vec<Course>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("{COURSE_SELECT} WHERE m.subject_id = ?1 AND p.deleted_at IS NULL ORDER BY m.sort_key, p.created_at"))?;
        let rows = stmt.query_map([subject_id], row_course)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn update_course(
        &self,
        page_id: &str,
        patch: CoursePatch,
        actor: &Actor,
    ) -> Result<Course> {
        {
            let conn = self.conn();
            if let Some(k) = &patch.kind {
                check(k, COURSE_KINDS, "type")?;
                conn.execute(
                    "UPDATE course_meta SET kind = ?2 WHERE page_id = ?1",
                    params![page_id, k],
                )?;
            }
            if let Some(s) = &patch.status {
                check(s, COURSE_STATUSES, "statut")?;
                conn.execute(
                    "UPDATE course_meta SET status = ?2 WHERE page_id = ?1",
                    params![page_id, s],
                )?;
            }
            if let Some(l) = &patch.last_review {
                conn.execute(
                    "UPDATE course_meta SET last_review = ?2 WHERE page_id = ?1",
                    params![page_id, l],
                )?;
            }
            if let Some(s) = &patch.subject_id {
                conn.execute(
                    "UPDATE course_meta SET subject_id = ?2 WHERE page_id = ?1",
                    params![page_id, s],
                )?;
            }
            log(&conn, actor, "course", page_id, "update", None, None)?;
        }
        self.get_course(page_id)
    }

    // ------------------------------------------------------------ Séances

    pub fn list_sessions(&self, subject_id: &str, status: Option<&str>) -> Result<Vec<Session>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {SESSION_COLS} FROM sessions WHERE subject_id = ?1 AND deleted_at IS NULL AND (?2 IS NULL OR status = ?2)
             ORDER BY CASE WHEN status = 'prevue' THEN 0 ELSE 1 END, queue_pos, COALESCE(date, '') DESC, created_at DESC"
        ))?;
        let rows = stmt.query_map(params![subject_id, status], row_session)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// La file du programme : séances prévues, dans l'ordre.
    pub fn upcoming_sessions(&self, subject_id: &str) -> Result<Vec<Session>> {
        self.list_sessions(subject_id, Some("prevue"))
    }

    /// Dernières séances faites, les plus récentes d'abord.
    pub fn recent_sessions(&self, subject_id: &str, limit: usize) -> Result<Vec<Session>> {
        let mut done = self.list_sessions(subject_id, Some("faite"))?;
        done.sort_by(|a, b| b.date.cmp(&a.date).then(b.done_at.cmp(&a.done_at)));
        done.truncate(limit);
        Ok(done)
    }

    pub fn get_session(&self, id: &str) -> Result<Session> {
        let conn = self.conn();
        conn.query_row(
            &format!("SELECT {SESSION_COLS} FROM sessions WHERE id = ?1 AND deleted_at IS NULL"),
            [id],
            row_session,
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("séance {id}")))
    }

    /// Crée une séance. Prévue : elle rejoint la fin de la file.
    pub fn create_session(
        &self,
        subject_id: &str,
        patch: SessionPatch,
        actor: &Actor,
    ) -> Result<Session> {
        let title = clean(patch.title.clone())
            .ok_or_else(|| Error::Invalid("titre de la séance".into()))?;
        let kind = patch.kind.clone().unwrap_or_else(|| "apprentissage".into());
        check(&kind, SESSION_KINDS, "type de séance")?;
        let status = patch.status.clone().unwrap_or_else(|| "prevue".into());
        check(&status, SESSION_STATUSES, "statut")?;
        let id = new_id();
        let ts = now();
        {
            let conn = self.conn();
            let pos: Option<f64> = if status == "prevue" {
                Some(conn.query_row("SELECT COALESCE(MAX(queue_pos), 0) + 1 FROM sessions WHERE subject_id = ?1 AND status = 'prevue'", [subject_id], |r| r.get(0))?)
            } else {
                None
            };
            conn.execute(
                "INSERT INTO sessions (id, subject_id, title, kind, status, queue_pos, created_by, created_at, updated_at, done_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
                params![id, subject_id, title, kind, status, pos, actor.as_str(), ts, if status == "faite" { Some(ts.clone()) } else { None }],
            )?;
        }
        let rest = SessionPatch {
            title: None,
            kind: None,
            status: None,
            ..patch
        };
        self.update_session(&id, rest, actor)
    }

    pub fn update_session(&self, id: &str, patch: SessionPatch, actor: &Actor) -> Result<Session> {
        let before = self.get_session(id)?;
        let mut sets: Vec<String> = vec![];
        let mut vals: Vec<Value> = vec![];
        let mut push = |col: &str, v: Value| {
            sets.push(format!("{col} = ?{}", vals.len() + 2));
            vals.push(v);
        };
        if let Some(t) = clean(patch.title) {
            push("title", Value::Text(t));
        }
        if let Some(k) = patch.kind {
            check(&k, SESSION_KINDS, "type de séance")?;
            push("kind", Value::Text(k));
        }
        if let Some(s) = patch.status {
            check(&s, SESSION_STATUSES, "statut")?;
            if s != before.status {
                if s == "faite" {
                    push("done_at", Value::Text(now()));
                    push("queue_pos", Value::Null);
                    if before.date.is_none() {
                        push("date", Value::Text(today()));
                    }
                }
                if s == "prevue" {
                    let pos: f64 = self.conn().query_row(
                        "SELECT COALESCE(MAX(queue_pos), 0) + 1 FROM sessions WHERE subject_id = ?1 AND status = 'prevue'",
                        [&before.subject_id],
                        |r| r.get(0),
                    )?;
                    push("queue_pos", Value::Real(pos));
                    push("done_at", Value::Null);
                }
            }
            push("status", Value::Text(s));
        }
        if let Some(d) = patch.date {
            push("date", d.map(Value::Text).unwrap_or(Value::Null));
        }
        if let Some(m) = patch.duration_min {
            push("duration_min", m.map(Value::Integer).unwrap_or(Value::Null));
        }
        for (key, v) in patch.texts {
            let col = camel_to_snake(&key);
            if SESSION_TEXT.contains(&col.as_str()) {
                push(&col, clean(v).map(Value::Text).unwrap_or(Value::Null));
            }
        }
        if !sets.is_empty() {
            sets.push(format!("updated_at = ?{}", vals.len() + 2));
            vals.push(Value::Text(now()));
            let sql = format!("UPDATE sessions SET {} WHERE id = ?1", sets.join(", "));
            let mut all = vec![Value::Text(id.to_string())];
            all.extend(vals);
            let conn = self.conn();
            conn.execute(&sql, params_from_iter(all))?;
        }
        let after = self.get_session(id)?;
        log(
            &self.conn(),
            actor,
            "session",
            id,
            "update",
            Some(&serde_json::to_value(&before)?),
            Some(&serde_json::to_value(&after)?),
        )?;
        Ok(after)
    }

    pub fn delete_session(&self, id: &str, actor: &Actor) -> Result<()> {
        let conn = self.conn();
        conn.execute(
            "UPDATE sessions SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        log(&conn, actor, "session", id, "delete", None, None)
    }

    /// Réordonne la file du programme.
    pub fn reorder_queue(&self, ids: &[String]) -> Result<()> {
        let conn = self.conn();
        for (i, id) in ids.iter().enumerate() {
            conn.execute(
                "UPDATE sessions SET queue_pos = ?2 WHERE id = ?1 AND status = 'prevue'",
                params![id, (i + 1) as f64],
            )?;
        }
        Ok(())
    }

    pub fn link_session_course(&self, session_id: &str, page_id: &str) -> Result<()> {
        self.conn().execute(
            "INSERT OR IGNORE INTO session_courses (session_id, page_id) VALUES (?1, ?2)",
            params![session_id, page_id],
        )?;
        Ok(())
    }

    pub fn session_courses(&self, session_id: &str) -> Result<Vec<Course>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("{COURSE_SELECT} JOIN session_courses sc ON sc.page_id = m.page_id WHERE sc.session_id = ?1 AND p.deleted_at IS NULL"))?;
        let rows = stmt.query_map([session_id], row_course)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ------------------------------------------------------------ Propositions

    pub fn list_proposals(&self, subject_id: &str) -> Result<Vec<Proposal>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, text, status, response, session_id, created_at FROM proposals WHERE subject_id = ?1 AND deleted_at IS NULL
             ORDER BY CASE status WHEN 'en_attente' THEN 0 WHEN 'prevue' THEN 1 ELSE 2 END, created_at DESC",
        )?;
        let rows = stmt.query_map([subject_id], |r| {
            Ok(Proposal {
                id: r.get(0)?,
                text: r.get(1)?,
                status: r.get(2)?,
                response: r.get(3)?,
                session_id: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_proposal(&self, subject_id: &str, text: &str, actor: &Actor) -> Result<Proposal> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("proposition vide".into()));
        }
        let id = new_id();
        let ts = now();
        let conn = self.conn();
        conn.execute(
            "INSERT INTO proposals (id, subject_id, text, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, subject_id, text, ts],
        )?;
        log(&conn, actor, "proposal", &id, "create", None, None)?;
        Ok(Proposal {
            id,
            text: text.into(),
            status: "en_attente".into(),
            response: None,
            session_id: None,
            created_at: ts,
        })
    }

    pub fn update_proposal(
        &self,
        id: &str,
        status: Option<String>,
        response: Option<Option<String>>,
        session_id: Option<Option<String>>,
        actor: &Actor,
    ) -> Result<()> {
        let conn = self.conn();
        if let Some(s) = &status {
            check(s, PROPOSAL_STATUSES, "statut")?;
            conn.execute(
                "UPDATE proposals SET status = ?2 WHERE id = ?1",
                params![id, s],
            )?;
        }
        if let Some(r) = response {
            conn.execute(
                "UPDATE proposals SET response = ?2 WHERE id = ?1",
                params![id, clean(r)],
            )?;
        }
        if let Some(s) = session_id {
            conn.execute(
                "UPDATE proposals SET session_id = ?2 WHERE id = ?1",
                params![id, s],
            )?;
        }
        conn.execute(
            "UPDATE proposals SET updated_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        log(&conn, actor, "proposal", id, "update", None, None)
    }

    pub fn delete_proposal(&self, id: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE proposals SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------ Journal d'erreurs

    pub fn list_errors(&self, subject_id: &str, include_resolved: bool) -> Result<Vec<ErrorEntry>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, notion, wrong, correct, explanation, count, last_seen, resolved_at FROM error_log
             WHERE subject_id = ?1 AND (?2 OR resolved_at IS NULL) ORDER BY resolved_at IS NOT NULL, count DESC, last_seen DESC",
        )?;
        let rows = stmt.query_map(params![subject_id, include_resolved], |r| {
            Ok(ErrorEntry {
                id: r.get(0)?,
                notion: r.get(1)?,
                wrong: r.get(2)?,
                correct: r.get(3)?,
                explanation: r.get(4)?,
                count: r.get(5)?,
                last_seen: r.get(6)?,
                resolved_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ajoute une erreur ; si la même erreur existe déjà, son compteur augmente.
    pub fn add_error(
        &self,
        subject_id: &str,
        notion: &str,
        wrong: &str,
        correct: &str,
        explanation: Option<String>,
        session_id: Option<String>,
        actor: &Actor,
    ) -> Result<ErrorEntry> {
        let (notion, wrong, correct) = (notion.trim(), wrong.trim(), correct.trim());
        if notion.is_empty() || wrong.is_empty() || correct.is_empty() {
            return Err(Error::Invalid(
                "notion, erreur et correction sont nécessaires".into(),
            ));
        }
        let existing = self
            .list_errors(subject_id, true)?
            .into_iter()
            .find(|e| norm(&e.notion) == norm(notion) && norm(&e.wrong) == norm(wrong));
        let conn = self.conn();
        let id = match existing {
            Some(e) => {
                conn.execute(
                    "UPDATE error_log SET count = count + 1, last_seen = ?2, correct = ?3, resolved_at = NULL, session_id = COALESCE(?4, session_id) WHERE id = ?1",
                    params![e.id, today(), correct, session_id],
                )?;
                e.id
            }
            None => {
                let id = new_id();
                conn.execute(
                    "INSERT INTO error_log (id, subject_id, notion, wrong, correct, explanation, last_seen, session_id, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![id, subject_id, notion, wrong, correct, clean(explanation), today(), session_id, now()],
                )?;
                id
            }
        };
        log(&conn, actor, "error", &id, "add", None, None)?;
        drop(conn);
        Ok(self
            .list_errors(subject_id, true)?
            .into_iter()
            .find(|e| e.id == id)
            .expect("erreur enregistrée"))
    }

    pub fn resolve_error(&self, id: &str, resolved: bool) -> Result<()> {
        self.conn().execute(
            "UPDATE error_log SET resolved_at = ?2 WHERE id = ?1",
            params![id, if resolved { Some(now()) } else { None }],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------ Bloc-notes et notions à revoir

    pub fn list_notepad(&self, subject_id: &str, include_done: bool) -> Result<Vec<NoteItem>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, kind, text, done_at, created_at FROM notepad WHERE subject_id = ?1 AND deleted_at IS NULL AND (?2 OR done_at IS NULL)
             ORDER BY done_at IS NOT NULL, created_at DESC",
        )?;
        let rows = stmt.query_map(params![subject_id, include_done], |r| {
            Ok(NoteItem {
                id: r.get(0)?,
                kind: r.get(1)?,
                text: r.get(2)?,
                done_at: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_note(
        &self,
        subject_id: &str,
        text: &str,
        kind: Option<String>,
        actor: &Actor,
    ) -> Result<NoteItem> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("note vide".into()));
        }
        let id = new_id();
        let ts = now();
        let conn = self.conn();
        conn.execute(
            "INSERT INTO notepad (id, subject_id, kind, text, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, subject_id, clean(kind), text, ts],
        )?;
        log(&conn, actor, "notepad", &id, "create", None, None)?;
        Ok(NoteItem {
            id,
            kind: None,
            text: text.into(),
            done_at: None,
            created_at: ts,
        })
    }

    pub fn update_note(&self, id: &str, text: Option<String>, done: Option<bool>) -> Result<()> {
        let conn = self.conn();
        if let Some(t) = clean(text) {
            conn.execute("UPDATE notepad SET text = ?2 WHERE id = ?1", params![id, t])?;
        }
        if let Some(d) = done {
            conn.execute(
                "UPDATE notepad SET done_at = ?2 WHERE id = ?1",
                params![id, if d { Some(now()) } else { None }],
            )?;
        }
        Ok(())
    }

    pub fn delete_note(&self, id: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE notepad SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn list_review_notions(&self, subject_id: &str) -> Result<Vec<ReviewNotion>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id, notion, created_at FROM review_notions WHERE subject_id = ?1 AND done_at IS NULL ORDER BY created_at")?;
        let rows = stmt.query_map([subject_id], |r| {
            Ok(ReviewNotion {
                id: r.get(0)?,
                notion: r.get(1)?,
                created_at: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ajoute une notion à revoir. Renvoie son identifiant, ou `None` si elle y était déjà.
    pub fn add_review_notion(&self, subject_id: &str, notion: &str) -> Result<Option<String>> {
        let notion = notion.trim();
        if notion.is_empty() {
            return Err(Error::Invalid("notion vide".into()));
        }
        if self
            .list_review_notions(subject_id)?
            .iter()
            .any(|n| norm(&n.notion) == norm(notion))
        {
            return Ok(None);
        }
        let id = new_id();
        self.conn().execute(
            "INSERT INTO review_notions (id, subject_id, notion, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id, subject_id, notion, now()],
        )?;
        Ok(Some(id))
    }

    pub fn review_notion_done(&self, id: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE review_notions SET done_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------ Niveau

    pub fn list_assessments(&self, subject_id: &str) -> Result<Vec<Assessment>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, skill, level, justification, assessed_by, date, session_id FROM assessments WHERE subject_id = ?1 ORDER BY date DESC, created_at DESC",
        )?;
        let rows = stmt.query_map([subject_id], |r| {
            Ok(Assessment {
                id: r.get(0)?,
                skill: r.get(1)?,
                level: r.get(2)?,
                justification: r.get(3)?,
                assessed_by: r.get(4)?,
                date: r.get(5)?,
                session_id: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Dernière évaluation de chaque compétence évaluée.
    pub fn current_levels(&self, subject_id: &str) -> Result<Vec<Assessment>> {
        let mut seen = std::collections::HashSet::new();
        Ok(self
            .list_assessments(subject_id)?
            .into_iter()
            .filter(|a| seen.insert(a.skill.clone()))
            .collect())
    }

    /// Une évaluation est toujours datée et justifiée : pas de progrès inventé.
    pub fn add_assessment(
        &self,
        subject_id: &str,
        skill: &str,
        level: &str,
        justification: &str,
        date: Option<String>,
        session_id: Option<String>,
        actor: &Actor,
    ) -> Result<Assessment> {
        if !SKILLS.iter().any(|(k, _)| *k == skill) {
            return Err(Error::Invalid(format!("compétence « {skill} »")));
        }
        check(level, LEVELS, "niveau")?;
        let justification = justification.trim();
        if justification.chars().count() < 10 {
            return Err(Error::Invalid(
                "une évaluation doit être justifiée (quelques phrases)".into(),
            ));
        }
        let a = Assessment {
            id: new_id(),
            skill: skill.into(),
            level: level.into(),
            justification: justification.into(),
            assessed_by: actor.as_str(),
            date: date.unwrap_or_else(today),
            session_id,
        };
        let conn = self.conn();
        conn.execute(
            "INSERT INTO assessments (id, subject_id, skill, level, justification, assessed_by, date, session_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![a.id, subject_id, a.skill, a.level, a.justification, a.assessed_by, a.date, a.session_id, now()],
        )?;
        log(
            &conn,
            actor,
            "assessment",
            &a.id,
            "create",
            None,
            Some(&serde_json::to_value(&a)?),
        )?;
        Ok(a)
    }

    // ------------------------------------------------------------ Contexte pédagogique

    pub fn charter(&self) -> Result<String> {
        Ok(self
            .setting("charter")?
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| DEFAULT_CHARTER.to_string()))
    }

    pub fn rhythm(&self) -> Result<i64> {
        Ok(self
            .setting("rhythmPerWeek")?
            .and_then(|v| v.as_i64())
            .unwrap_or(3))
    }

    pub fn learning_context(&self, subject_id: &str) -> Result<LearningContext> {
        let subject = self
            .list_subjects(true)?
            .into_iter()
            .find(|s| s.id == subject_id)
            .ok_or_else(|| Error::NotFound(format!("matière {subject_id}")))?;
        let levels = self.current_levels(subject_id)?;
        let untested = SKILLS
            .iter()
            .filter(|(k, _)| !levels.iter().any(|a| &a.skill == k))
            .map(|(_, l)| l.to_string())
            .collect();
        let mut courses = self.list_courses(subject_id)?;
        courses.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        courses.truncate(15);
        let reading = self.current_book_title()?;
        Ok(LearningContext {
            today: today(),
            charter: self.charter()?,
            rhythm_per_week: self.rhythm()?,
            notepad: self.list_notepad(subject_id, false)?,
            proposals: self
                .list_proposals(subject_id)?
                .into_iter()
                .filter(|p| p.status == "en_attente" || p.status == "prevue")
                .collect(),
            next_sessions: self
                .upcoming_sessions(subject_id)?
                .into_iter()
                .take(6)
                .collect(),
            recent_sessions: self.recent_sessions(subject_id, 3)?,
            errors: self
                .list_errors(subject_id, false)?
                .into_iter()
                .take(15)
                .collect(),
            review_notions: self.list_review_notions(subject_id)?,
            levels,
            untested_skills: untested,
            courses,
            current_reading: reading,
            subject,
        })
    }
}

fn camel_to_snake(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> (tempfile::TempDir, Atlas, String) {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.seed_subjects().unwrap();
        let en = a.english().unwrap().id;
        (d, a, en)
    }

    fn patch(title: &str) -> SessionPatch {
        SessionPatch {
            title: Some(title.into()),
            ..Default::default()
        }
    }

    #[test]
    fn queue_and_report() {
        let (_d, a, en) = atlas();
        let s1 = a
            .create_session(&en, patch("Séance 2, consolider les modaux"), &Actor::User)
            .unwrap();
        let s2 = a
            .create_session(&en, patch("Séance 3, phrasal verbs"), &Actor::User)
            .unwrap();
        assert_eq!(
            a.upcoming_sessions(&en)
                .unwrap()
                .iter()
                .map(|s| s.id.clone())
                .collect::<Vec<_>>(),
            vec![s1.id.clone(), s2.id.clone()]
        );
        a.reorder_queue(&[s2.id.clone(), s1.id.clone()]).unwrap();
        assert_eq!(a.upcoming_sessions(&en).unwrap()[0].id, s2.id);

        let mut texts = std::collections::BTreeMap::new();
        texts.insert(
            "strengths".to_string(),
            Some("Très bonnes autocorrections".to_string()),
        );
        texts.insert("toReview".to_string(), Some("might not".to_string()));
        let done = a
            .update_session(
                &s2.id,
                SessionPatch {
                    status: Some("faite".into()),
                    duration_min: Some(Some(20)),
                    texts,
                    ..Default::default()
                },
                &Actor::Ai("claude".into()),
            )
            .unwrap();
        assert_eq!(done.status, "faite");
        assert!(done.date.is_some() && done.queue_pos.is_none());
        assert_eq!(
            done.strengths.as_deref(),
            Some("Très bonnes autocorrections")
        );
        assert_eq!(done.to_review.as_deref(), Some("might not"));
        assert_eq!(a.upcoming_sessions(&en).unwrap().len(), 1);
        assert_eq!(a.recent_sessions(&en, 5).unwrap()[0].id, s2.id);
        assert!(a
            .create_session(
                &en,
                SessionPatch {
                    kind: Some("zumba".into()),
                    ..patch("x")
                },
                &Actor::User
            )
            .is_err());
    }

    #[test]
    fn errors_count_and_assessments_need_justification() {
        let (_d, a, en) = atlas();
        a.add_error(
            &en,
            "Present perfect",
            "I live here since 2022",
            "I have lived here since 2022",
            None,
            None,
            &Actor::User,
        )
        .unwrap();
        let e = a
            .add_error(
                &en,
                "present perfect",
                "I live here since 2022",
                "I've lived here since 2022",
                None,
                None,
                &Actor::User,
            )
            .unwrap();
        assert_eq!(e.count, 2);
        assert!(a
            .add_assessment(
                &en,
                "grammaire",
                "B1",
                "ok",
                None,
                None,
                &Actor::Ai("claude".into())
            )
            .is_err());
        assert!(a
            .add_assessment(
                &en,
                "grammaire",
                "B7",
                "Justification suffisante ici.",
                None,
                None,
                &Actor::User
            )
            .is_err());
        a.add_assessment(
            &en,
            "grammaire",
            "A2",
            "Bases solides, temps du passé encore fragiles.",
            Some("2026-09-01".into()),
            None,
            &Actor::User,
        )
        .unwrap();
        a.add_assessment(
            &en,
            "grammaire",
            "B1",
            "Present perfect maîtrisé à l’écrit et à l’oral.",
            Some("2026-11-01".into()),
            None,
            &Actor::User,
        )
        .unwrap();
        let cur = a.current_levels(&en).unwrap();
        assert_eq!(cur.len(), 1);
        assert_eq!(cur[0].level, "B1");
        assert_eq!(
            a.list_assessments(&en).unwrap().len(),
            2,
            "l’historique est conservé"
        );
        let ctx = a.learning_context(&en).unwrap();
        assert_eq!(ctx.untested_skills.len(), 7);
        assert_eq!(ctx.errors.len(), 1);
        assert!(ctx.charter.contains("bienveillant"));
    }

    #[test]
    fn notepad_proposals_courses() {
        let (_d, a, en) = atlas();
        a.add_note(
            &en,
            "Prononcer « thoroughly »",
            Some("mot".into()),
            &Actor::User,
        )
        .unwrap();
        let p = a
            .add_proposal(&en, "Revoir les verbes irréguliers", &Actor::User)
            .unwrap();
        a.update_proposal(
            &p.id,
            Some("integree".into()),
            Some(Some("Intégré à la séance 4".into())),
            None,
            &Actor::Ai("claude".into()),
        )
        .unwrap();
        assert_eq!(a.list_proposals(&en).unwrap()[0].status, "integree");
        let c = a
            .create_course(
                NewCourse {
                    subject_id: en.clone(),
                    title: "Present perfect".into(),
                    kind: Some("cours".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let c = a
            .update_course(
                &c.page_id,
                CoursePatch {
                    status: Some("acquis".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        assert_eq!(c.status, "acquis");
        assert!(a
            .update_course(
                &c.page_id,
                CoursePatch {
                    status: Some("parfait".into()),
                    ..Default::default()
                },
                &Actor::User
            )
            .is_err());
        let ctx = a.learning_context(&en).unwrap();
        assert_eq!(
            (ctx.notepad.len(), ctx.courses.len(), ctx.proposals.len()),
            (1, 1, 0)
        );
    }
}

// ---------------------------------------------------------------- Reprise de Notion

/// Données d'anglais reprises de Notion (Sherlock Holmes, séances).
const NOTION_ENGLISH: &str = include_str!("../data/anglais_notion.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedBook {
    title: String,
    author: String,
    genre: String,
    level: String,
    status: String,
    chapters_total: i64,
    objective: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedChapter {
    number: i64,
    title: String,
    status: String,
    content: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedSession {
    title: String,
    kind: String,
    date: Option<String>,
    duration_min: Option<i64>,
    objective: Option<String>,
    appreciation: Option<String>,
    strengths: Option<String>,
    to_review: Option<String>,
    content: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedEnglish {
    book: SeedBook,
    chapter: SeedChapter,
    done_sessions: Vec<SeedSession>,
    planned_sessions: Vec<SeedSession>,
}

impl Atlas {
    /// Une seule fois : reprend la lecture en cours, les comptes rendus et le
    /// programme d'anglais de Notion.
    pub fn seed_english_from_notion(&self) -> Result<()> {
        if self.setting("englishNotionSeeded")?.is_some() {
            return Ok(());
        }
        let data: SeedEnglish = serde_json::from_str(NOTION_ENGLISH)?;
        let en = self.english()?.id;
        let sys = Actor::System;

        let book = self.create_book(
            Some(en.clone()),
            crate::reading::BookInput {
                title: Some(data.book.title),
                author: Some(Some(data.book.author)),
                genre: Some(Some(data.book.genre)),
                level: Some(Some(data.book.level)),
                status: Some(data.book.status),
                chapters_total: Some(Some(data.book.chapters_total)),
                objective: Some(Some(data.book.objective)),
                ..Default::default()
            },
        )?;
        let ch = self.create_chapter(
            &book.id,
            &data.chapter.title,
            Some(data.chapter.number),
            Some(data.chapter.content),
            &sys,
        )?;
        self.set_chapter_status(&ch.page_id, &data.chapter.status)?;
        self.conn().execute(
            "UPDATE chapters SET finished_at = '2026-11-26' WHERE page_id = ?1",
            [&ch.page_id],
        )?;
        self.sync_deck_from_page(&ch.page_id, Some(en.clone()))?;

        let texts = |s: &SeedSession| {
            let mut m = std::collections::BTreeMap::new();
            m.insert("objective".to_string(), s.objective.clone());
            m.insert("appreciation".to_string(), s.appreciation.clone());
            m.insert("strengths".to_string(), s.strengths.clone());
            m.insert("toReview".to_string(), s.to_review.clone());
            m.insert("content".to_string(), s.content.clone());
            m
        };
        for s in &data.done_sessions {
            self.create_session(
                &en,
                SessionPatch {
                    title: Some(s.title.clone()),
                    kind: Some(s.kind.clone()),
                    status: Some("faite".into()),
                    date: Some(s.date.clone()),
                    duration_min: Some(s.duration_min),
                    texts: texts(s),
                },
                &sys,
            )?;
        }
        for s in &data.planned_sessions {
            self.create_session(
                &en,
                SessionPatch {
                    title: Some(s.title.clone()),
                    kind: Some(s.kind.clone()),
                    texts: texts(s),
                    ..Default::default()
                },
                &sys,
            )?;
        }
        self.set_setting("englishNotionSeeded", &serde_json::Value::Bool(true))
    }
}

#[cfg(test)]
mod seed_tests {
    use super::*;

    #[test]
    fn notion_english_seed() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.seed_subjects().unwrap();
        a.seed_english_from_notion().unwrap();
        a.seed_english_from_notion().unwrap();
        let en = a.english().unwrap().id;
        assert_eq!(a.recent_sessions(&en, 10).unwrap().len(), 4);
        let up = a.upcoming_sessions(&en).unwrap();
        assert_eq!(up.len(), 8);
        assert!(up[0].title.starts_with("Séance 2"));
        let books = a.list_books().unwrap();
        assert_eq!((books.len(), books[0].chapters_done), (1, 1));
        let decks = a.list_decks(Some(&en)).unwrap();
        assert!(
            decks[0].total >= 50,
            "vocabulaire et expressions du chapitre 1 : {}",
            decks[0].total
        );
        assert!(!NOTION_ENGLISH.contains('—'));
    }
}
