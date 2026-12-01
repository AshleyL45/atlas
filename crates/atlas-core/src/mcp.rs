//! Serveur MCP d'Atlas : la « prise » que l'application Claude (ou toute IA
//! compatible MCP) branche pour lire et enrichir Atlas.
//!
//! Le transport (lignes JSON sur l'entrée et la sortie standard) est assuré par
//! l'exécutable ; ce module ne fait que répondre aux messages JSON-RPC, ce qui
//! le rend facile à tester. Chaque outil vérifie les autorisations de l'espace
//! concerné, et chaque écriture est rangée dans le journal de l'IA.

use serde::Serialize;
use serde_json::{json, Value};

use crate::actor::Actor;
use crate::ai::{
    page_permission_space, report_format_help, Access, ActionLog, PlannedSession, SessionReport,
    UndoOp,
};
use crate::culture::{norm, NewCard};
use crate::error::{Error, Result};
use crate::learning::{NewCourse, SessionPatch};
use crate::markdown::{doc_to_markdown, markdown_to_doc};
use crate::pages::{NewPage, PagePatch};
use crate::reading::BookInput;
use crate::themes::ThemePatch;
use crate::Atlas;

const DEFAULT_PROTOCOL: &str = "2025-06-18";

const INSTRUCTIONS: &str = "Atlas est le second cerveau local de la personne (une application Windows hors ligne). \
Tu peux y lire et y enregistrer ses apprentissages, son carnet de culture, ses notes, son pense-bête et son calendrier, selon les autorisations qu'elle a choisies. \
Pour une séance d'anglais : appelle d'abord get_learning_context (programme, propositions, bloc-notes, erreurs récurrentes, niveau, charte pédagogique) et respecte la charte. \
À la fin de la séance, appelle save_session_report une seule fois avec le compte rendu complet. \
Ton : bienveillant, jamais culpabilisant ; la personne avance à son rythme, sans rattrapage. \
Écris en français (l'anglais pour les contenus d'apprentissage), en Markdown pour les pages, et n'utilise jamais de tiret cadratin. \
Toutes tes modifications apparaissent dans le journal de l'IA d'Atlas et peuvent être annulées.";

/// État d'une connexion (une par processus).
pub struct McpServer<'a> {
    atlas: &'a Atlas,
    actor: Actor,
}

impl<'a> McpServer<'a> {
    pub fn new(atlas: &'a Atlas) -> Self {
        Self {
            atlas,
            actor: Actor::Ai("claude".into()),
        }
    }

    /// Traite un message JSON-RPC. Renvoie la réponse, ou `None` pour une notification.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = msg.get("id").cloned();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let id = id?; // notification : pas de réponse
        let result = match method {
            "initialize" => Ok(self.initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_list() })),
            "tools/call" => Ok(self.call(&params)),
            "resources/list" => Ok(json!({ "resources": [] })),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            _ => Err((-32601, format!("méthode inconnue : {method}"))),
        };
        Some(match result {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err((code, message)) => {
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
            }
        })
    }

    fn initialize(&mut self, params: &Value) -> Value {
        let client = params
            .pointer("/clientInfo/name")
            .and_then(|n| n.as_str())
            .unwrap_or("ia")
            .to_lowercase();
        let name = if client.contains("claude") {
            "claude".to_string()
        } else {
            client
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(24)
                .collect::<String>()
        };
        self.actor = Actor::Ai(if name.is_empty() { "ia".into() } else { name });
        let version = params
            .get("protocolVersion")
            .and_then(|v| v.as_str())
            .unwrap_or(DEFAULT_PROTOCOL);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "atlas", "title": "Atlas", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        })
    }

    fn call(&self, params: &Value) -> Value {
        let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        match self.run(name, &args) {
            Ok(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
            Err(e) => {
                json!({ "content": [{ "type": "text", "text": e.to_string() }], "isError": true })
            }
        }
    }

    fn need(&self, space: &str, access: Access) -> Result<()> {
        self.atlas.require_ai(space, access)
    }

    fn run(&self, name: &str, a: &Value) -> Result<String> {
        let at = self.atlas;
        let me = &self.actor;
        match name {
            // ------------------------------------------------ Vue d'ensemble
            "get_overview" => {
                let perms = at.ai_permissions()?;
                let mut o = json!({
                    "aujourdhui": crate::learning::today(),
                    "autorisations": perms,
                    "conseil": "Commence par get_learning_context pour une séance d'anglais.",
                });
                if at.ai_access("anglais")? >= Access::Read {
                    let en = at.english()?;
                    o["anglais"] = json!({
                        "seancesPrevues": at.upcoming_sessions(&en.id)?.len(),
                        "cartesARevoir": at.due_count()?,
                        "lectureEnCours": at.current_book_title()?,
                    });
                }
                if at.ai_access("culture")? >= Access::Read {
                    o["culture"] = json!({ "fiches": at.list_cards()?.len(), "idees": at.list_themes()?.len() });
                }
                pretty(&o)
            }

            // ------------------------------------------------ Anglais
            "get_learning_context" => {
                self.need("anglais", Access::Read)?;
                let subject = self.subject(a)?;
                let mut ctx = serde_json::to_value(at.learning_context(&subject)?)?;
                ctx["formatCompteRendu"] =
                    json!("Utilise save_session_report à la fin de la séance.");
                pretty(&ctx)
            }
            "list_sessions" => {
                self.need("anglais", Access::Read)?;
                let subject = self.subject(a)?;
                let status = a.get("status").and_then(|s| s.as_str());
                let limit = a.get("limit").and_then(|l| l.as_u64()).unwrap_or(20) as usize;
                let mut list = at.list_sessions(&subject, status)?;
                if status == Some("faite") || status.is_none() {
                    list.sort_by(|x, y| y.date.cmp(&x.date));
                }
                let brief: Vec<Value> = list
                    .into_iter()
                    .take(limit)
                    .map(|s| json!({ "id": s.id, "titre": s.title, "type": s.kind, "statut": s.status, "date": s.date, "objectif": s.objective, "appreciation": s.appreciation }))
                    .collect();
                pretty(&brief)
            }
            "get_session" => {
                self.need("anglais", Access::Read)?;
                pretty(&at.get_session(str_arg(a, "id")?)?)
            }
            "save_session_report" => {
                self.need("anglais", Access::Write)?;
                let subject = self.subject(a)?;
                let r: SessionReport = serde_json::from_value(a.clone())?;
                let action = at.apply_session_report(&subject, r, me, "save_session_report")?;
                Ok(done(&action.summary, &action.details))
            }
            "record_learning" => {
                self.need("anglais", Access::Write)?;
                let subject = self.subject(a)?;
                let r: SessionReport = serde_json::from_value(a.clone())?;
                let mut log = ActionLog::default();
                at.apply_extras(&subject, r.session_id.as_deref(), &r, me, &mut log)?;
                if log.details.is_empty() {
                    return Err(Error::Invalid("rien à enregistrer".into()));
                }
                let action = at.record_ai_action(
                    me,
                    "record_learning",
                    "Suivi d'apprentissage mis à jour",
                    log,
                )?;
                Ok(done(&action.summary, &action.details))
            }
            "plan_sessions" => {
                self.need("anglais", Access::Write)?;
                let subject = self.subject(a)?;
                let sessions: Vec<PlannedSession> =
                    serde_json::from_value(a.get("sessions").cloned().unwrap_or_default())?;
                if sessions.is_empty() {
                    return Err(Error::Invalid("aucune séance".into()));
                }
                let r = SessionReport {
                    next_sessions: sessions,
                    ..Default::default()
                };
                let mut log = ActionLog::default();
                at.apply_extras(&subject, None, &r, me, &mut log)?;
                let action = at.record_ai_action(me, "plan_sessions", "Programme complété", log)?;
                Ok(done(&action.summary, &action.details))
            }
            "update_planned_session" => {
                self.need("anglais", Access::Write)?;
                let id = str_arg(a, "id")?;
                let before = at.get_session(id)?;
                let mut patch = SessionPatch {
                    title: opt_str(a, "title"),
                    kind: opt_str(a, "kind"),
                    ..Default::default()
                };
                if let Some(o) = opt_str(a, "objective") {
                    patch.texts.insert("objective".into(), Some(o));
                }
                let s = at.update_session(id, patch, me)?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Séance « {} » modifiée", s.title),
                    Some(UndoOp::RestoreSession {
                        session: Box::new(before),
                    }),
                );
                let action =
                    at.record_ai_action(me, name, &format!("Séance modifiée : {}", s.title), log)?;
                Ok(done(&action.summary, &action.details))
            }
            "reorder_programme" => {
                self.need("anglais", Access::Write)?;
                let subject = self.subject(a)?;
                let ids: Vec<String> =
                    serde_json::from_value(a.get("ids").cloned().unwrap_or_default())?;
                let before: Vec<(String, Option<f64>)> = at
                    .upcoming_sessions(&subject)?
                    .into_iter()
                    .map(|s| (s.id, s.queue_pos))
                    .collect();
                at.reorder_queue(&ids)?;
                let mut log = ActionLog::default();
                log.add(
                    format!("{} séance(s) réordonnée(s)", ids.len()),
                    Some(UndoOp::RestoreQueue { positions: before }),
                );
                let action = at.record_ai_action(me, name, "Programme réorganisé", log)?;
                Ok(done(&action.summary, &action.details))
            }
            "list_courses" => {
                self.need("anglais", Access::Read)?;
                let subject = self.subject(a)?;
                let list: Vec<Value> = at
                    .list_courses(&subject)?
                    .into_iter()
                    .map(|c| json!({ "pageId": c.page_id, "titre": c.title, "type": c.kind, "statut": c.status, "dossier": c.parent_id, "derniereRevision": c.last_review }))
                    .collect();
                pretty(&list)
            }
            "create_course" => {
                self.need("anglais", Access::Write)?;
                let subject = self.subject(a)?;
                let content = opt_str(a, "markdown").map(|md| self.md(&md));
                let c = at.create_course(
                    NewCourse {
                        subject_id: subject,
                        title: str_arg(a, "title")?.to_string(),
                        kind: opt_str(a, "kind"),
                        parent_id: opt_str(a, "folderId"),
                        content,
                        content_text: None,
                    },
                    me,
                )?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Nouveau cours « {} »", c.title),
                    Some(UndoOp::TrashPage {
                        id: c.page_id.clone(),
                    }),
                );
                if a.get("markdown").is_some() {
                    if let Ok(r) = at.sync_deck_from_page(&c.page_id, Some(c.subject_id.clone())) {
                        if r.total > 0 {
                            log.add(
                                format!("{} flashcard(s) tirées du vocabulaire", r.total),
                                Some(UndoOp::DeleteDeck { id: r.deck_id }),
                            );
                        }
                    }
                }
                let action =
                    at.record_ai_action(me, name, &format!("Cours créé : {}", c.title), log)?;
                Ok(format!(
                    "{}\npageId : {}",
                    done(&action.summary, &action.details),
                    c.page_id
                ))
            }
            "set_course_status" => {
                self.need("anglais", Access::Write)?;
                let page_id = str_arg(a, "pageId")?;
                let before = at.get_course(page_id)?;
                let c = at.update_course(
                    page_id,
                    crate::learning::CoursePatch {
                        status: opt_str(a, "status"),
                        last_review: opt_str(a, "lastReview").map(Some),
                        ..Default::default()
                    },
                    me,
                )?;
                let mut log = ActionLog::default();
                log.add(
                    format!("« {} » : {}", c.title, c.status),
                    Some(UndoOp::RestoreCourse {
                        page_id: c.page_id.clone(),
                        status: before.status,
                        last_review: before.last_review,
                    }),
                );
                let action =
                    at.record_ai_action(me, name, &format!("Statut du cours : {}", c.title), log)?;
                Ok(done(&action.summary, &action.details))
            }
            "list_flashcard_decks" => {
                self.need("anglais", Access::Read)?;
                pretty(&at.list_decks(None)?)
            }
            "sync_flashcards_from_page" => {
                self.need("anglais", Access::Write)?;
                let page_id = str_arg(a, "pageId")?;
                let had = at.deck_for_page(page_id)?;
                let r = at.sync_deck_from_page(page_id, None)?;
                let mut log = ActionLog::default();
                let undo = if had.is_none() {
                    Some(UndoOp::DeleteDeck {
                        id: r.deck_id.clone(),
                    })
                } else {
                    None
                };
                log.add(
                    format!(
                        "Paquet à jour : {} ajoutée(s), {} modifiée(s), {} retirée(s)",
                        r.added, r.updated, r.removed
                    ),
                    undo,
                );
                let action =
                    at.record_ai_action(me, name, "Flashcards mises à jour depuis une page", log)?;
                Ok(done(&action.summary, &action.details))
            }
            "list_books" => {
                self.need("anglais", Access::Read)?;
                let mut out = vec![];
                for b in at.list_books()? {
                    let chapters: Vec<Value> = at
                        .list_chapters(&b.id)?
                        .into_iter()
                        .map(|c| json!({ "pageId": c.page_id, "numero": c.number, "titre": c.title, "statut": c.status }))
                        .collect();
                    out.push(json!({ "id": b.id, "titre": b.title, "auteur": b.author, "niveau": b.level, "statut": b.status, "chapitresPrevus": b.chapters_total, "chapitres": chapters }));
                }
                pretty(&out)
            }
            "add_book" => {
                self.need("anglais", Access::Write)?;
                let en = self.subject(a)?;
                let b = at.create_book(
                    Some(en),
                    BookInput {
                        title: Some(str_arg(a, "title")?.to_string()),
                        author: opt_str(a, "author").map(Some),
                        level: opt_str(a, "level").map(Some),
                        genre: opt_str(a, "genre").map(Some),
                        chapters_total: a.get("chaptersTotal").and_then(|n| n.as_i64()).map(Some),
                        ..Default::default()
                    },
                )?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Nouveau livre « {} »", b.title),
                    Some(UndoOp::DeleteBook { id: b.id.clone() }),
                );
                let action =
                    at.record_ai_action(me, name, &format!("Livre ajouté : {}", b.title), log)?;
                Ok(format!(
                    "{}\nid : {}",
                    done(&action.summary, &action.details),
                    b.id
                ))
            }
            "create_chapter" => {
                self.need("anglais", Access::Write)?;
                let content = opt_str(a, "markdown").map(|md| self.md(&md));
                let c = at.create_chapter(
                    str_arg(a, "bookId")?,
                    str_arg(a, "title")?,
                    None,
                    content,
                    me,
                )?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Chapitre {} « {} »", c.number, c.title),
                    Some(UndoOp::TrashPage {
                        id: c.page_id.clone(),
                    }),
                );
                let action =
                    at.record_ai_action(me, name, &format!("Chapitre créé : {}", c.title), log)?;
                Ok(format!(
                    "{}\npageId : {}",
                    done(&action.summary, &action.details),
                    c.page_id
                ))
            }
            "set_chapter_status" => {
                self.need("anglais", Access::Write)?;
                let page_id = str_arg(a, "pageId")?;
                let before = at
                    .chapter_for_page(page_id)?
                    .ok_or_else(|| Error::NotFound("chapitre".into()))?;
                at.set_chapter_status(page_id, str_arg(a, "status")?)?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Chapitre « {} » : {}", before.title, str_arg(a, "status")?),
                    Some(UndoOp::RestoreChapterStatus {
                        page_id: page_id.into(),
                        status: before.status,
                    }),
                );
                let action = at.record_ai_action(
                    me,
                    name,
                    &format!("Statut du chapitre : {}", before.title),
                    log,
                )?;
                Ok(done(&action.summary, &action.details))
            }

            // ------------------------------------------------ Pages
            "search" => {
                let q = str_arg(a, "query")?;
                let limit = a.get("limit").and_then(|l| l.as_u64()).unwrap_or(15) as u32;
                let mut out = vec![];
                for h in at.search_pages(q, limit * 2)? {
                    if self.can_read_page_space(&h.space)? {
                        out.push(json!({ "id": h.id, "titre": h.title, "espace": h.space, "extrait": h.snippet.replace("[[", "").replace("]]", "") }));
                    }
                }
                out.truncate(limit as usize);
                if at.ai_access("culture")? >= Access::Read {
                    let themes: Vec<Value> = at.search_themes(q, 10)?.into_iter().map(|t| json!({ "idee": t.title, "id": t.id, "format": t.format, "explore": t.page_id.is_some() })).collect();
                    if !themes.is_empty() {
                        return pretty(&json!({ "pages": out, "banqueDeThemes": themes }));
                    }
                }
                pretty(&out)
            }
            "read_page" => {
                let id = str_arg(a, "id")?;
                let page = at.get_page(id)?;
                if !self.can_read_page_space(&page.space)? {
                    return Err(Error::Forbidden(
                        "Cette page n'est pas accessible à l'IA.".into(),
                    ));
                }
                let mut meta = json!({ "id": page.id, "titre": page.title, "espace": page.space, "modifieeLe": page.updated_at });
                if let Ok(c) = at.get_course(id) {
                    meta["cours"] = json!({ "type": c.kind, "statut": c.status, "derniereRevision": c.last_review });
                }
                if let Some(c) = at.chapter_for_page(id)? {
                    meta["chapitre"] =
                        json!({ "livre": c.book_id, "numero": c.number, "statut": c.status });
                }
                if let Ok(c) = at.get_card(id) {
                    meta["fiche"] = json!({ "format": c.format, "domaine": c.domain_id, "statut": c.status_id, "periode": c.period_label });
                }
                Ok(format!(
                    "{}\n\n---\n\n{}",
                    serde_json::to_string_pretty(&meta)?,
                    doc_to_markdown(&page.content)
                ))
            }
            "write_page" => {
                let id = str_arg(a, "id")?;
                let page = at.get_page(id)?;
                let space = page_permission_space(&page.space).ok_or_else(|| {
                    Error::Forbidden("Cette page n'est pas accessible à l'IA.".into())
                })?;
                self.need(space, Access::Write)?;
                let md = str_arg(a, "markdown")?;
                let new_doc = self.md(md);
                let content = if a.get("mode").and_then(|m| m.as_str()) == Some("append") {
                    let mut doc = page.content.clone();
                    let extra = new_doc
                        .get("content")
                        .and_then(|c| c.as_array())
                        .cloned()
                        .unwrap_or_default();
                    match doc.get_mut("content").and_then(|c| c.as_array_mut()) {
                        Some(list) => list.extend(extra),
                        None => doc = new_doc,
                    }
                    doc
                } else {
                    new_doc
                };
                at.update_page(
                    id,
                    PagePatch {
                        content: Some(content),
                        title: opt_str(a, "title"),
                        ..Default::default()
                    },
                    me,
                )?;
                let mut log = ActionLog::default();
                let undo = at
                    .latest_version_id(id)?
                    .map(|v| UndoOp::RestoreVersion { version_id: v });
                log.add(
                    format!(
                        "Page « {} » {}",
                        page.title,
                        if a.get("mode").and_then(|m| m.as_str()) == Some("append") {
                            "complétée"
                        } else {
                            "réécrite"
                        }
                    ),
                    undo,
                );
                if let Some(deck) = at.deck_for_page(id)? {
                    let r = at.sync_deck_from_page(id, deck.subject_id)?;
                    log.add(format!("Flashcards à jour ({} au total)", r.total), None);
                }
                let action =
                    at.record_ai_action(me, name, &format!("Page modifiée : {}", page.title), log)?;
                Ok(done(&action.summary, &action.details))
            }
            "create_note" => {
                self.need("notes", Access::Write)?;
                let content = self.md(opt_str(a, "markdown").as_deref().unwrap_or(""));
                let p = at.create_page(
                    NewPage {
                        space: "notes".into(),
                        title: Some(str_arg(a, "title")?.to_string()),
                        content: Some(content),
                        ..Default::default()
                    },
                    me,
                )?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Nouvelle note « {} »", p.title),
                    Some(UndoOp::TrashPage { id: p.id.clone() }),
                );
                let action =
                    at.record_ai_action(me, name, &format!("Note créée : {}", p.title), log)?;
                Ok(format!(
                    "{}\nid : {}",
                    done(&action.summary, &action.details),
                    p.id
                ))
            }

            // ------------------------------------------------ Culture
            "list_culture_cards" => {
                self.need("culture", Access::Read)?;
                let domains = at.list_domains()?;
                let statuses = at.list_statuses()?;
                let q = opt_str(a, "query").map(|q| norm(&q));
                let list: Vec<Value> = at
                    .list_cards()?
                    .into_iter()
                    .filter(|c| q.as_ref().is_none_or(|q| norm(&c.title).contains(q.as_str())))
                    .map(|c| {
                        json!({
                            "pageId": c.page_id,
                            "titre": c.title,
                            "format": c.format,
                            "domaine": c.domain_id.as_ref().and_then(|d| domains.iter().find(|x| &x.id == d)).map(|d| d.name.clone()),
                            "statut": c.status_id.as_ref().and_then(|s| statuses.iter().find(|x| &x.id == s)).map(|s| s.name.clone()),
                            "periode": c.period_label,
                        })
                    })
                    .collect();
                pretty(&list)
            }
            "create_culture_card" => {
                self.need("culture", Access::Write)?;
                let domain_id = opt_str(a, "domain").and_then(|d| {
                    at.list_domains()
                        .ok()?
                        .into_iter()
                        .find(|x| norm(&x.name) == norm(&d))
                        .map(|x| x.id)
                });
                let content = opt_str(a, "markdown").map(|md| self.md(&md));
                let template = content.is_none();
                let card = at.create_card(
                    NewCard {
                        title: str_arg(a, "title")?.to_string(),
                        domain_id,
                        format: opt_str(a, "format"),
                        content,
                        template,
                        ..Default::default()
                    },
                    me,
                )?;
                let mut log = ActionLog::default();
                log.add(
                    format!("Nouvelle fiche « {} »", card.title),
                    Some(UndoOp::TrashPage {
                        id: card.page_id.clone(),
                    }),
                );
                let action =
                    at.record_ai_action(me, name, &format!("Fiche créée : {}", card.title), log)?;
                Ok(format!(
                    "{}\npageId : {}",
                    done(&action.summary, &action.details),
                    card.page_id
                ))
            }
            "list_themes" => {
                self.need("culture", Access::Read)?;
                let cats = at.theme_categories()?;
                let cat_filter = opt_str(a, "category").map(|c| norm(&c));
                let q = opt_str(a, "query").map(|q| norm(&q));
                let unexplored = a
                    .get("unexploredOnly")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                let list: Vec<Value> = at
                    .list_themes()?
                    .into_iter()
                    .filter(|t| !unexplored || t.page_id.is_none())
                    .filter(|t| {
                        let cat = t.category_id.as_ref().and_then(|c| cats.iter().find(|x| &x.id == c)).map(|c| norm(&c.name)).unwrap_or_default();
                        cat_filter.as_ref().is_none_or(|f| cat.contains(f.as_str()))
                    })
                    .filter(|t| q.as_ref().is_none_or(|q| norm(&format!("{} {}", t.title, t.description.clone().unwrap_or_default())).contains(q.as_str())))
                    .take(200)
                    .map(|t| {
                        json!({
                            "id": t.id,
                            "idee": t.title,
                            "categorie": t.category_id.as_ref().and_then(|c| cats.iter().find(|x| &x.id == c)).map(|c| c.name.clone()),
                            "format": t.format,
                            "explore": t.page_id.is_some(),
                        })
                    })
                    .collect();
                let names: Vec<String> = cats.iter().map(|c| c.name.clone()).collect();
                pretty(&json!({ "categories": names, "idees": list }))
            }
            "add_themes" => {
                self.need("culture", Access::Write)?;
                let items = a
                    .get("themes")
                    .and_then(|t| t.as_array())
                    .cloned()
                    .unwrap_or_default();
                if items.is_empty() {
                    return Err(Error::Invalid("aucune idée".into()));
                }
                let mut log = ActionLog::default();
                for t in items {
                    let title = t
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if title.is_empty() {
                        continue;
                    }
                    let category_id = match t
                        .get("category")
                        .and_then(|v| v.as_str())
                        .filter(|c| !c.trim().is_empty())
                    {
                        Some(c) => match at
                            .theme_categories()?
                            .into_iter()
                            .find(|x| norm(&x.name) == norm(c) || norm(&x.name).contains(&norm(c)))
                        {
                            Some(x) => Some(x.id),
                            None => {
                                let created = at.create_theme_category(c.trim(), None)?;
                                log.add(format!("Nouvelle catégorie « {} »", created.name), None);
                                Some(created.id)
                            }
                        },
                        None => None,
                    };
                    let format = t
                        .get("format")
                        .and_then(|v| v.as_str())
                        .map(|f| f.to_lowercase());
                    let theme = at.add_theme(&title, category_id, format, me)?;
                    if let Some(desc) = t
                        .get("description")
                        .and_then(|v| v.as_str())
                        .filter(|d| !d.trim().is_empty())
                    {
                        at.update_theme(
                            &theme.id,
                            ThemePatch {
                                description: Some(Some(desc.trim().into())),
                                ..Default::default()
                            },
                            me,
                        )?;
                    }
                    log.add(
                        format!("Idée « {} »", theme.title),
                        Some(UndoOp::DeleteTheme { id: theme.id }),
                    );
                }
                let n = log.undo.len();
                let action = at.record_ai_action(
                    me,
                    name,
                    &format!("{n} idée(s) ajoutée(s) à la banque de thèmes"),
                    log,
                )?;
                Ok(done(&action.summary, &action.details))
            }

            // ------------------------------------------------ Organisation
            "list_inbox" => {
                self.need("pensebete", Access::Read)?;
                let list: Vec<Value> = at.inbox_list(false)?.into_iter().map(|i| json!({ "id": i.id, "texte": i.text, "type": i.kind, "le": i.created_at })).collect();
                pretty(&list)
            }
            "add_to_inbox" => {
                self.need("pensebete", Access::Write)?;
                let items = a
                    .get("items")
                    .and_then(|t| t.as_array())
                    .cloned()
                    .unwrap_or_default();
                let mut log = ActionLog::default();
                for it in items {
                    let text = it.get("text").and_then(|v| v.as_str()).unwrap_or("");
                    let kind = it.get("kind").and_then(|v| v.as_str()).map(String::from);
                    let item = at.inbox_add(text, kind, me)?;
                    log.add(
                        format!("Pense-bête : {}", item.text),
                        Some(UndoOp::DeleteInbox { id: item.id }),
                    );
                }
                if log.undo.is_empty() {
                    return Err(Error::Invalid("aucune note".into()));
                }
                let action = at.record_ai_action(me, name, "Ajouté au pense-bête", log)?;
                Ok(done(&action.summary, &action.details))
            }
            "list_events" => {
                self.need("agenda", Access::Read)?;
                let today = crate::learning::today();
                let from = opt_str(a, "from").unwrap_or_else(|| today.clone());
                let to = opt_str(a, "to").unwrap_or_else(|| {
                    chrono::NaiveDate::parse_from_str(&today, "%Y-%m-%d")
                        .map(|d| {
                            (d + chrono::Duration::days(14))
                                .format("%Y-%m-%d")
                                .to_string()
                        })
                        .unwrap_or(today.clone())
                });
                let list: Vec<Value> = at
                    .events_between(&from, &to)?
                    .into_iter()
                    .map(|o| json!({ "titre": o.event.title, "debut": o.start, "fin": o.end, "journee": o.event.all_day, "lieu": o.event.location, "type": o.event.kind }))
                    .collect();
                pretty(&list)
            }
            "get_day" => {
                self.need("quotidien", Access::Read)?;
                let date = opt_str(a, "date").unwrap_or_else(crate::learning::today);
                let v = at.day_view(&date)?;
                // Le petit mot du jour reste privé, quoi qu'il arrive.
                let habits: Vec<Value> = v
                    .habits
                    .into_iter()
                    .map(|h| json!({ "action": h.habit.name, "faite": h.done }))
                    .collect();
                pretty(&json!({ "date": v.date, "actions": habits }))
            }
            "session_report_format" => Ok(report_format_help()),
            _ => Err(Error::Invalid(format!("outil inconnu : {name}"))),
        }
    }

    fn subject(&self, a: &Value) -> Result<String> {
        match opt_str(a, "subject") {
            Some(name) => self
                .atlas
                .list_subjects(false)?
                .into_iter()
                .find(|s| norm(&s.name) == norm(&name) || s.id == name)
                .map(|s| s.id)
                .ok_or_else(|| Error::NotFound(format!("matière {name}"))),
            None => Ok(self.atlas.english()?.id),
        }
    }

    fn can_read_page_space(&self, page_space: &str) -> Result<bool> {
        Ok(match page_permission_space(page_space) {
            Some(s) => self.atlas.ai_access(s)? >= Access::Read,
            None => false,
        })
    }

    /// Markdown vers document, en reliant les [[Titres]] aux pages existantes.
    fn md(&self, md: &str) -> Value {
        let at = self.atlas;
        markdown_to_doc(md, &|title| {
            at.find_pages_by_title(title, 5)
                .ok()?
                .into_iter()
                .find(|p| norm(&p.title) == norm(title))
                .map(|p| p.id)
        })
    }
}

fn str_arg<'v>(a: &'v Value, key: &str) -> Result<&'v str> {
    a.get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| Error::Invalid(format!("paramètre manquant : {key}")))
}

fn opt_str(a: &Value, key: &str) -> Option<String> {
    a.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn pretty<T: Serialize>(v: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(v)?)
}

fn done(summary: &str, details: &[String]) -> String {
    let mut s = format!("Enregistré dans Atlas : {summary}.");
    for d in details {
        s.push_str(&format!("\n- {d}"));
    }
    s.push_str("\n(Visible et annulable dans le journal de l'IA d'Atlas.)");
    s
}

// ---------------------------------------------------------------- Description des outils

fn tool(
    name: &str,
    title: &str,
    description: &str,
    properties: Value,
    required: &[&str],
    read_only: bool,
) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
        "annotations": { "title": title, "readOnlyHint": read_only, "destructiveHint": false, "openWorldHint": false },
    })
}

fn report_schema() -> Value {
    let mut props = serde_json::Map::new();
    props.insert(
        "subject".into(),
        json!({ "type": "string", "description": "Matière (Anglais par défaut)" }),
    );
    props.insert("sessionId".into(), json!({ "type": "string", "description": "Séance prévue que l'on vient de faire (id du programme), si c'est le cas" }));
    props.insert("title".into(), json!({ "type": "string" }));
    props.insert(
        "date".into(),
        json!({ "type": "string", "description": "AAAA-MM-JJ" }),
    );
    props.insert(
        "kind".into(),
        json!({ "type": "string", "enum": crate::learning::SESSION_KINDS }),
    );
    props.insert("durationMin".into(), json!({ "type": "integer" }));
    for (k, l) in crate::ai::REPORT_FIELDS {
        props.insert((*k).into(), json!({ "type": "string", "description": l }));
    }
    props.extend(learning_lists());
    Value::Object(props)
}

fn learning_lists() -> serde_json::Map<String, Value> {
    let v = json!({
        "errors": { "type": "array", "description": "Erreurs à ajouter au journal (une erreur déjà connue voit son compteur augmenter)", "items": { "type": "object", "properties": {
            "notion": { "type": "string" }, "wrong": { "type": "string" }, "correct": { "type": "string" }, "explanation": { "type": "string" } }, "required": ["wrong", "correct"] } },
        "reviewNotions": { "type": "array", "items": { "type": "string" }, "description": "Notions à revoir" },
        "deckName": { "type": "string", "description": "Paquet de flashcards (créé s'il n'existe pas)" },
        "flashcards": { "type": "array", "items": { "type": "object", "properties": {
            "front": { "type": "string", "description": "anglais" }, "back": { "type": "string", "description": "français" }, "example": { "type": "string" } }, "required": ["front", "back"] } },
        "levels": { "type": "array", "description": "Nouvelle évaluation CECRL, seulement si elle est vraiment justifiée", "items": { "type": "object", "properties": {
            "skill": { "type": "string", "enum": crate::learning::SKILLS.iter().map(|(k, _)| *k).collect::<Vec<_>>() },
            "level": { "type": "string", "enum": crate::learning::LEVELS }, "justification": { "type": "string" } }, "required": ["skill", "level", "justification"] } },
        "nextSessions": { "type": "array", "description": "Séances à ajouter au programme", "items": planned_schema() },
        "proposals": { "type": "array", "description": "Réponses aux propositions de l'élève", "items": { "type": "object", "properties": {
            "id": { "type": "string" }, "status": { "type": "string", "enum": ["prevue", "integree", "ecartee"] }, "response": { "type": "string" } }, "required": ["id", "status"] } },
    });
    v.as_object().cloned().unwrap_or_default()
}

fn planned_schema() -> Value {
    json!({ "type": "object", "properties": {
        "title": { "type": "string" },
        "kind": { "type": "string", "enum": crate::learning::SESSION_KINDS },
        "objective": { "type": "string" },
        "first": { "type": "boolean", "description": "true pour la placer en tête du programme" } }, "required": ["title"] })
}

pub fn tool_list() -> Vec<Value> {
    let subject = json!({ "type": "string", "description": "Matière (Anglais par défaut)" });
    let mut record = learning_lists();
    record.insert("subject".into(), subject.clone());
    record.insert(
        "sessionId".into(),
        json!({ "type": "string", "description": "Séance liée, facultatif" }),
    );
    vec![
        tool("get_overview", "Vue d'ensemble d'Atlas", "Date du jour, autorisations accordées à l'IA et chiffres clés. Utile en début de conversation.", json!({}), &[], true),
        tool("get_learning_context", "Contexte d'apprentissage", "Tout ce qu'il faut savoir avant une séance : charte pédagogique, rythme, bloc-notes, propositions, programme, dernières séances, erreurs récurrentes, notions à revoir, niveau CECRL, cours, lecture en cours.", json!({ "subject": subject }), &[], true),
        tool("list_sessions", "Séances", "Liste les séances (prévues dans l'ordre du programme, ou faites).", json!({ "subject": subject, "status": { "type": "string", "enum": ["prevue", "faite"] }, "limit": { "type": "integer" } }), &[], true),
        tool("get_session", "Compte rendu d'une séance", "Toutes les rubriques d'une séance.", json!({ "id": { "type": "string" } }), &["id"], true),
        tool("save_session_report", "Enregistrer le compte rendu", "À appeler une fois à la fin d'une séance : enregistre le compte rendu complet et, en même temps, les erreurs, notions à revoir, flashcards, niveaux, prochaines séances et réponses aux propositions. Si la séance faisait partie du programme, passe son sessionId.", report_schema(), &[], false),
        tool("record_learning", "Mettre à jour le suivi", "Ajoute des erreurs, notions à revoir, flashcards, évaluations, séances au programme ou réponses aux propositions, en dehors d'un compte rendu.", Value::Object(record), &[], false),
        tool("plan_sessions", "Compléter le programme", "Ajoute des séances au programme (à la fin, ou en tête avec first).", json!({ "subject": subject, "sessions": { "type": "array", "items": planned_schema() } }), &["sessions"], false),
        tool("update_planned_session", "Modifier une séance prévue", "Change le titre, le type ou l'objectif d'une séance.", json!({ "id": { "type": "string" }, "title": { "type": "string" }, "kind": { "type": "string", "enum": crate::learning::SESSION_KINDS }, "objective": { "type": "string" } }), &["id"], false),
        tool("reorder_programme", "Réorganiser le programme", "Nouvel ordre des séances prévues (liste complète des ids).", json!({ "subject": subject, "ids": { "type": "array", "items": { "type": "string" } } }), &["ids"], false),
        tool("list_courses", "Cours et fiches", "Cours, fiches et dossiers d'une matière.", json!({ "subject": subject }), &[], true),
        tool("create_course", "Créer un cours", "Crée un cours en Markdown. Un tableau | Mot | Sens | Exemple | sous un titre « Vocabulaire » ou « Expressions » devient automatiquement un paquet de flashcards.", json!({
            "subject": subject, "title": { "type": "string" }, "kind": { "type": "string", "enum": crate::learning::COURSE_KINDS },
            "markdown": { "type": "string" }, "folderId": { "type": "string", "description": "pageId d'un dossier" } }), &["title"], false),
        tool("set_course_status", "Statut d'un cours", "À apprendre, en cours, à revoir ou acquis ; date de dernière révision.", json!({ "pageId": { "type": "string" }, "status": { "type": "string", "enum": crate::learning::COURSE_STATUSES }, "lastReview": { "type": "string" } }), &["pageId"], false),
        tool("list_flashcard_decks", "Paquets de flashcards", "Paquets avec nombre de cartes, à revoir et apprises.", json!({}), &[], true),
        tool("sync_flashcards_from_page", "Flashcards depuis une page", "Met à jour le paquet d'un cours ou d'un chapitre à partir de ses tableaux de vocabulaire.", json!({ "pageId": { "type": "string" } }), &["pageId"], false),
        tool("list_books", "Lectures", "Livres en anglais et leurs chapitres.", json!({}), &[], true),
        tool("add_book", "Ajouter un livre", "Nouveau livre à lire.", json!({ "title": { "type": "string" }, "author": { "type": "string" }, "level": { "type": "string" }, "genre": { "type": "string" }, "chaptersTotal": { "type": "integer" } }), &["title"], false),
        tool("create_chapter", "Créer un chapitre", "Nouveau chapitre d'un livre. Sans Markdown, le modèle de chapitre est utilisé (vocabulaire, expressions, résumé oral, corrections).", json!({ "bookId": { "type": "string" }, "title": { "type": "string" }, "markdown": { "type": "string" } }), &["bookId", "title"], false),
        tool("set_chapter_status", "Statut d'un chapitre", "À lire, en cours ou terminé.", json!({ "pageId": { "type": "string" }, "status": { "type": "string", "enum": ["a_lire", "en_cours", "termine"] } }), &["pageId", "status"], false),
        tool("search", "Rechercher", "Recherche plein texte dans les pages autorisées (et la banque de thèmes).", json!({ "query": { "type": "string" }, "limit": { "type": "integer" } }), &["query"], true),
        tool("read_page", "Lire une page", "Contenu d'une page en Markdown, avec ses propriétés.", json!({ "id": { "type": "string" } }), &["id"], true),
        tool("write_page", "Écrire dans une page", "Remplace (mode replace) ou complète (mode append) le contenu d'une page, en Markdown. Une version est conservée avant chaque modification. Pour remplir un chapitre, lis-le d'abord et réécris-le en entier en gardant les tableaux.", json!({
            "id": { "type": "string" }, "markdown": { "type": "string" }, "mode": { "type": "string", "enum": ["replace", "append"] }, "title": { "type": "string" } }), &["id", "markdown"], false),
        tool("create_note", "Créer une note", "Nouvelle page dans les notes personnelles.", json!({ "title": { "type": "string" }, "markdown": { "type": "string" } }), &["title"], false),
        tool("list_culture_cards", "Carnet de culture", "Fiches du carnet de culture (format, domaine, statut, période).", json!({ "query": { "type": "string" } }), &[], true),
        tool("create_culture_card", "Créer une fiche", "Nouvelle fiche du carnet de culture. Sans Markdown, le squelette de fiche est utilisé.", json!({
            "title": { "type": "string" }, "format": { "type": "string", "enum": ["panorama", "dossier", "focus"] }, "domain": { "type": "string", "description": "Nom du domaine (Histoire, Philosophie…)" }, "markdown": { "type": "string" } }), &["title"], false),
        tool("list_themes", "Banque de thèmes", "Idées de sujets à explorer, par catégorie.", json!({ "category": { "type": "string" }, "query": { "type": "string" }, "unexploredOnly": { "type": "boolean" } }), &[], true),
        tool("add_themes", "Ajouter des idées", "Ajoute des idées à la banque de thèmes (la catégorie est créée si besoin).", json!({ "themes": { "type": "array", "items": { "type": "object", "properties": {
            "title": { "type": "string" }, "category": { "type": "string" }, "format": { "type": "string", "enum": ["panorama", "dossier", "focus"] }, "description": { "type": "string" } }, "required": ["title"] } } }), &["themes"], false),
        tool("list_inbox", "Pense-bête", "Notes rapides en attente.", json!({}), &[], true),
        tool("add_to_inbox", "Noter dans le pense-bête", "Ajoute des notes rapides.", json!({ "items": { "type": "array", "items": { "type": "object", "properties": {
            "text": { "type": "string" }, "kind": { "type": "string", "enum": crate::inbox::KINDS } }, "required": ["text"] } } }), &["items"], false),
        tool("list_events", "Calendrier", "Rendez-vous entre deux dates (14 prochains jours par défaut).", json!({ "from": { "type": "string" }, "to": { "type": "string" } }), &[], true),
        tool("get_day", "Actions du jour", "Actions du jour cochées ou non (le petit mot du jour reste privé).", json!({ "date": { "type": "string" } }), &[], true),
        tool("session_report_format", "Format du compte rendu", "Explique le format de compte rendu à coller dans Atlas (mode sans connexion).", json!({}), &[], true),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(s: &mut McpServer, name: &str, args: Value) -> (bool, String) {
        let r = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
        let res = &r["result"];
        (
            res["isError"].as_bool().unwrap(),
            res["content"][0]["text"].as_str().unwrap().to_string(),
        )
    }

    #[test]
    fn protocol_and_tools() {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        a.seed_subjects().unwrap();
        a.seed_culture_defaults().unwrap();
        let mut s = McpServer::new(&a);
        let init = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-11-25", "clientInfo": { "name": "claude-ai" } } })).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
        assert!(s
            .handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .is_none());
        let tools = s
            .handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .unwrap();
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"save_session_report") && names.contains(&"add_themes"));
        assert!(!tools.to_string().contains('—'), "pas de tiret cadratin");

        let (err, ctx) = call(&mut s, "get_learning_context", json!({}));
        assert!(!err, "{ctx}");
        assert!(ctx.contains("charter"));

        let (err, out) = call(
            &mut s,
            "create_course",
            json!({ "title": "Present perfect", "markdown": "## Vocabulaire\n\n| Mot | Sens | Exemple |\n| --- | --- | --- |\n| ever | déjà | Have you ever? |\n| yet | encore | Not yet. |\n" }),
        );
        assert!(!err, "{out}");
        assert!(out.contains("2 flashcard"));
        let page_id = out
            .lines()
            .last()
            .unwrap()
            .trim_start_matches("pageId : ")
            .to_string();
        let (_, read) = call(&mut s, "read_page", json!({ "id": page_id }));
        assert!(read.contains("| ever | déjà | Have you ever? |"));

        let (err, out) = call(
            &mut s,
            "write_page",
            json!({ "id": page_id, "markdown": "## Exercices\n\n- [ ] Traduire", "mode": "append" }),
        );
        assert!(!err, "{out}");
        let (_, read) = call(&mut s, "read_page", json!({ "id": page_id }));
        assert!(read.contains("- [ ] Traduire") && read.contains("| ever |"));

        let (err, out) = call(
            &mut s,
            "add_themes",
            json!({ "themes": [{ "title": "Les Vikings", "category": "Histoire nordique", "format": "Panorama" }] }),
        );
        assert!(!err, "{out}");

        // Les écritures sont journalisées et annulables, avec l'IA comme auteur.
        let actions = a.list_ai_actions(10).unwrap();
        assert_eq!(actions.len(), 3);
        assert!(actions.iter().all(|x| x.actor == "ai:claude"));
        a.undo_ai_action(&actions[1].id).unwrap(); // write_page
        let (_, read) = call(&mut s, "read_page", json!({ "id": page_id }));
        assert!(
            !read.contains("Traduire"),
            "la page est revenue à sa version d'avant"
        );

        // Autorisations.
        a.set_ai_permission("anglais", "lecture").unwrap();
        let (err, out) = call(
            &mut s,
            "plan_sessions",
            json!({ "sessions": [{ "title": "X" }] }),
        );
        assert!(err && out.contains("Paramètres"));
        a.set_ai_permission("anglais", "aucun").unwrap();
        let (err, _) = call(&mut s, "read_page", json!({ "id": page_id }));
        assert!(err);
        let (_, found) = call(&mut s, "search", json!({ "query": "perfect" }));
        assert!(
            !found.contains(&page_id),
            "la recherche ne montre pas les espaces fermés"
        );

        // Le journal intime n'est jamais lisible.
        let j = a
            .create_page(
                NewPage {
                    space: "journal".into(),
                    title: Some("Privé".into()),
                    ..Default::default()
                },
                &Actor::User,
            )
            .unwrap();
        let (err, _) = call(&mut s, "read_page", json!({ "id": j.id }));
        assert!(err);
        let unknown = s
            .handle(&json!({ "jsonrpc": "2.0", "id": 9, "method": "nope" }))
            .unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
    }
}
