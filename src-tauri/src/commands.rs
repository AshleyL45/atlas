//! Commandes appelées par l'interface. Elles ne font que relayer vers
//! `atlas-core`, où se trouve toute la logique métier.

use std::collections::BTreeMap;

use atlas_core::backup::BackupInfo;
use atlas_core::media::Media;
use atlas_core::pages::{NewPage, Page, PagePatch, PageSummary, PageVersion, SearchHit};
use atlas_core::{Actor, Error};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::AppState;

type R<T> = Result<T, Error>;

// Toute action venant de l'interface est faite par la personne elle-même.
const ME: Actor = Actor::User;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    data_dir: String,
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: State<AppState>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.atlas.data_dir().display().to_string(),
    }
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    app.opener()
        .open_path(state.atlas.data_dir().display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> R<BTreeMap<String, serde_json::Value>> {
    state.atlas.settings()
}

#[tauri::command]
pub fn settings_set(state: State<AppState>, key: String, value: serde_json::Value) -> R<()> {
    state.atlas.set_setting(&key, &value)
}

#[tauri::command]
pub fn pages_list(
    state: State<AppState>,
    space: String,
    include_deleted: Option<bool>,
) -> R<Vec<PageSummary>> {
    state
        .atlas
        .list_pages(&space, include_deleted.unwrap_or(false))
}

#[tauri::command]
pub fn pages_recent(state: State<AppState>, limit: Option<u32>) -> R<Vec<PageSummary>> {
    state.atlas.recent_pages(limit.unwrap_or(8))
}

#[tauri::command]
pub fn page_get(state: State<AppState>, id: String) -> R<Page> {
    state.atlas.get_page(&id)
}

#[tauri::command]
pub fn page_create(state: State<AppState>, page: NewPage) -> R<Page> {
    state.atlas.create_page(page, &ME)
}

#[tauri::command]
pub fn page_update(state: State<AppState>, id: String, patch: PagePatch) -> R<Page> {
    state.atlas.update_page(&id, patch, &ME)
}

#[tauri::command]
pub fn page_trash(state: State<AppState>, id: String) -> R<()> {
    state.atlas.trash_page(&id, &ME)
}

#[tauri::command]
pub fn page_restore(state: State<AppState>, id: String) -> R<()> {
    state.atlas.restore_page(&id, &ME)
}

#[tauri::command]
pub fn page_delete_forever(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_page_forever(&id, &ME)
}

#[tauri::command]
pub fn pages_search(
    state: State<AppState>,
    query: String,
    limit: Option<u32>,
) -> R<Vec<SearchHit>> {
    state.atlas.search_pages(&query, limit.unwrap_or(20))
}

#[tauri::command]
pub fn page_versions(state: State<AppState>, id: String) -> R<Vec<PageVersion>> {
    state.atlas.page_versions(&id)
}

#[tauri::command]
pub fn page_restore_version(state: State<AppState>, version_id: String) -> R<Page> {
    state.atlas.restore_version(&version_id, &ME)
}

/// Reçoit le fichier en binaire brut (bien plus rapide qu'un tableau JSON) ;
/// son nom d'origine arrive dans l'en-tête `x-file-name`.
#[tauri::command]
pub fn media_save(state: State<AppState>, request: Request<'_>) -> R<Media> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(Error::Invalid("contenu de fichier attendu".into()));
    };
    let name = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .unwrap_or_else(|| "image.png".into());
    state.atlas.save_media(&name, bytes)
}

#[tauri::command]
pub fn backup_now(state: State<AppState>) -> R<BackupInfo> {
    state.atlas.backup_now(false)
}

#[tauri::command]
pub fn backups_list(state: State<AppState>) -> R<Vec<BackupInfo>> {
    state.atlas.list_backups()
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------- Quotidien

use atlas_core::agenda::{Event, EventInput, Occurrence};
use atlas_core::daily::{DayNote, DayView, DoneEntry, Habit, HabitPatch, Schedule, Stats};
use atlas_core::inbox::{InboxItem, InboxPatch};

#[tauri::command]
pub fn habits_list(state: State<AppState>, include_archived: Option<bool>) -> R<Vec<Habit>> {
    state.atlas.list_habits(include_archived.unwrap_or(false))
}

#[tauri::command]
pub fn habit_create(
    state: State<AppState>,
    name: String,
    icon: Option<String>,
    schedule: Option<Schedule>,
) -> R<Habit> {
    state
        .atlas
        .create_habit(&name, icon, schedule.unwrap_or(Schedule::Daily), &ME)
}

#[tauri::command]
pub fn habit_update(state: State<AppState>, id: String, patch: HabitPatch) -> R<Habit> {
    state.atlas.update_habit(&id, patch, &ME)
}

#[tauri::command]
pub fn day_view(state: State<AppState>, date: String) -> R<DayView> {
    state.atlas.day_view(&date)
}

#[tauri::command]
pub fn habit_set_done(state: State<AppState>, habit_id: String, date: String, done: bool) -> R<()> {
    state.atlas.set_habit_done(&habit_id, &date, done, &ME)
}

#[tauri::command]
pub fn done_entries(state: State<AppState>, from: String, to: String) -> R<Vec<DoneEntry>> {
    state.atlas.done_entries(&from, &to)
}

#[tauri::command]
pub fn day_note_set(
    state: State<AppState>,
    date: String,
    text: String,
    mood: Option<String>,
) -> R<DayNote> {
    state.atlas.set_day_note(&date, &text, mood, &ME)
}

#[tauri::command]
pub fn day_note_page(state: State<AppState>, date: String) -> R<String> {
    state.atlas.day_note_page(&date)
}

#[tauri::command]
pub fn stats(state: State<AppState>, from: String, to: String) -> R<Stats> {
    state.atlas.stats(&from, &to)
}

// ---------------------------------------------------------------- Pense-bête

#[tauri::command]
pub fn inbox_list(state: State<AppState>, include_done: Option<bool>) -> R<Vec<InboxItem>> {
    state.atlas.inbox_list(include_done.unwrap_or(false))
}

#[tauri::command]
pub fn inbox_add(state: State<AppState>, text: String, kind: Option<String>) -> R<InboxItem> {
    state.atlas.inbox_add(&text, kind, &ME)
}

#[tauri::command]
pub fn inbox_update(state: State<AppState>, id: String, patch: InboxPatch) -> R<InboxItem> {
    state.atlas.inbox_update(&id, patch, &ME)
}

#[tauri::command]
pub fn inbox_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.inbox_delete(&id, &ME)
}

#[tauri::command]
pub fn inbox_move(state: State<AppState>, id: String, space: String) -> R<String> {
    state.atlas.inbox_move_to_page(&id, &space, &ME)
}

// ---------------------------------------------------------------- Agenda

#[tauri::command]
pub fn events_between(state: State<AppState>, from: String, to: String) -> R<Vec<Occurrence>> {
    state.atlas.events_between(&from, &to)
}

#[tauri::command]
pub fn events_upcoming(state: State<AppState>, limit: Option<usize>) -> R<Vec<Occurrence>> {
    state
        .atlas
        .upcoming_events(chrono::Local::now().naive_local(), limit.unwrap_or(5))
}

#[tauri::command]
pub fn event_create(state: State<AppState>, input: EventInput) -> R<Event> {
    state.atlas.create_event(input, &ME)
}

#[tauri::command]
pub fn event_update(state: State<AppState>, id: String, input: EventInput) -> R<Event> {
    state.atlas.update_event(&id, input, &ME)
}

#[tauri::command]
pub fn event_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_event(&id, &ME)
}

// ---------------------------------------------------------------- Carnet de culture

use atlas_core::culture::{CardPatch, CultureCard, Domain, NewCard, Status};
use atlas_core::themes::{ExploreOptions, ImportReport, Theme, ThemeCategory, ThemePatch};

#[tauri::command]
pub fn domains_list(state: State<AppState>) -> R<Vec<Domain>> {
    state.atlas.list_domains()
}

#[tauri::command]
pub fn domain_create(state: State<AppState>, name: String, parent_id: Option<String>) -> R<Domain> {
    state.atlas.create_domain(&name, parent_id)
}

#[tauri::command]
pub fn domain_rename(state: State<AppState>, id: String, name: String) -> R<()> {
    state.atlas.rename_domain(&id, &name)
}

#[tauri::command]
pub fn domain_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_domain(&id)
}

#[tauri::command]
pub fn statuses_list(state: State<AppState>) -> R<Vec<Status>> {
    state.atlas.list_statuses()
}

#[tauri::command]
pub fn status_create(state: State<AppState>, name: String, tone: String) -> R<Status> {
    state.atlas.create_status(&name, &tone)
}

#[tauri::command]
pub fn status_update(state: State<AppState>, id: String, name: String, tone: String) -> R<()> {
    state.atlas.update_status(&id, &name, &tone)
}

#[tauri::command]
pub fn status_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_status(&id)
}

#[tauri::command]
pub fn cards_list(state: State<AppState>) -> R<Vec<CultureCard>> {
    state.atlas.list_cards()
}

#[tauri::command]
pub fn card_get(state: State<AppState>, page_id: String) -> R<CultureCard> {
    state.atlas.get_card(&page_id)
}

#[tauri::command]
pub fn card_create(state: State<AppState>, card: NewCard) -> R<CultureCard> {
    state.atlas.create_card(card, &ME)
}

#[tauri::command]
pub fn card_update(state: State<AppState>, page_id: String, patch: CardPatch) -> R<CultureCard> {
    state.atlas.update_card(&page_id, patch, &ME)
}

#[tauri::command]
pub fn pages_relate(state: State<AppState>, a: String, b: String) -> R<()> {
    state.atlas.relate_pages(&a, &b)
}

#[tauri::command]
pub fn pages_unrelate(state: State<AppState>, a: String, b: String) -> R<()> {
    state.atlas.unrelate_pages(&a, &b)
}

#[tauri::command]
pub fn pages_related(state: State<AppState>, id: String) -> R<Vec<PageSummary>> {
    state.atlas.related_pages(&id)
}

#[tauri::command]
pub fn pages_backlinks(state: State<AppState>, id: String) -> R<Vec<PageSummary>> {
    state.atlas.backlinks(&id)
}

#[tauri::command]
pub fn pages_find(
    state: State<AppState>,
    query: String,
    limit: Option<u32>,
) -> R<Vec<PageSummary>> {
    state.atlas.find_pages_by_title(&query, limit.unwrap_or(8))
}

// ---------------------------------------------------------------- Banque de thèmes

#[tauri::command]
pub fn theme_categories(state: State<AppState>) -> R<Vec<ThemeCategory>> {
    state.atlas.theme_categories()
}

#[tauri::command]
pub fn theme_category_create(
    state: State<AppState>,
    name: String,
    emoji: Option<String>,
) -> R<ThemeCategory> {
    state.atlas.create_theme_category(&name, emoji)
}

#[tauri::command]
pub fn theme_category_update(
    state: State<AppState>,
    id: String,
    name: String,
    emoji: Option<String>,
) -> R<()> {
    state.atlas.update_theme_category(&id, &name, emoji)
}

#[tauri::command]
pub fn theme_category_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_theme_category(&id)
}

#[tauri::command]
pub fn themes_list(state: State<AppState>) -> R<Vec<Theme>> {
    state.atlas.list_themes()
}

#[tauri::command]
pub fn theme_add(
    state: State<AppState>,
    title: String,
    category_id: Option<String>,
    format: Option<String>,
) -> R<Theme> {
    state.atlas.add_theme(&title, category_id, format, &ME)
}

#[tauri::command]
pub fn theme_update(state: State<AppState>, id: String, patch: ThemePatch) -> R<Theme> {
    state.atlas.update_theme(&id, patch, &ME)
}

#[tauri::command]
pub fn theme_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_theme(&id, &ME)
}

#[tauri::command]
pub fn theme_random(
    state: State<AppState>,
    category_id: Option<String>,
    seed: u64,
) -> R<Option<Theme>> {
    state.atlas.random_theme(category_id.as_deref(), seed)
}

#[tauri::command]
pub fn theme_explore(state: State<AppState>, id: String, options: ExploreOptions) -> R<String> {
    state.atlas.explore_theme(&id, options, &ME)
}

#[tauri::command]
pub fn themes_import(state: State<AppState>, markdown: String, dry_run: bool) -> R<ImportReport> {
    state.atlas.import_theme_bank(&markdown, dry_run, &ME)
}

#[tauri::command]
pub fn themes_search(state: State<AppState>, query: String, limit: Option<usize>) -> R<Vec<Theme>> {
    state.atlas.search_themes(&query, limit.unwrap_or(8))
}

#[tauri::command]
pub fn page_duplicate(state: State<AppState>, id: String) -> R<String> {
    state.atlas.duplicate_page(&id, &ME)
}

#[tauri::command]
pub fn theme_category_delete_all(state: State<AppState>, id: String) -> R<u32> {
    state.atlas.delete_theme_category_with_themes(&id, &ME)
}

// ---------------------------------------------------------------- Apprentissages

use atlas_core::cards::{Card, Deck, SyncReport};
use atlas_core::learning::{
    Assessment, Course, CoursePatch, ErrorEntry, LearningContext, NewCourse, NoteItem, Proposal,
    ReviewNotion, Session, SessionPatch, Subject,
};
use atlas_core::reading::{Book, BookInput, Chapter};

#[tauri::command]
pub fn subjects_list(state: State<AppState>, include_archived: Option<bool>) -> R<Vec<Subject>> {
    state.atlas.list_subjects(include_archived.unwrap_or(false))
}
#[tauri::command]
pub fn subject_english(state: State<AppState>) -> R<Subject> {
    state.atlas.english()
}
#[tauri::command]
pub fn subject_create(state: State<AppState>, name: String, icon: Option<String>) -> R<Subject> {
    state.atlas.create_subject(&name, icon)
}
#[tauri::command]
pub fn subject_update(
    state: State<AppState>,
    id: String,
    name: Option<String>,
    archived: Option<bool>,
) -> R<()> {
    state.atlas.update_subject(&id, name, None, archived)
}
#[tauri::command]
pub fn courses_list(state: State<AppState>, subject_id: String) -> R<Vec<Course>> {
    state.atlas.list_courses(&subject_id)
}
#[tauri::command]
pub fn course_get(state: State<AppState>, page_id: String) -> R<Course> {
    state.atlas.get_course(&page_id)
}
#[tauri::command]
pub fn course_create(state: State<AppState>, course: NewCourse) -> R<Course> {
    state.atlas.create_course(course, &ME)
}
#[tauri::command]
pub fn course_update(state: State<AppState>, page_id: String, patch: CoursePatch) -> R<Course> {
    state.atlas.update_course(&page_id, patch, &ME)
}
#[tauri::command]
pub fn sessions_list(
    state: State<AppState>,
    subject_id: String,
    status: Option<String>,
) -> R<Vec<Session>> {
    state.atlas.list_sessions(&subject_id, status.as_deref())
}
#[tauri::command]
pub fn session_get(state: State<AppState>, id: String) -> R<Session> {
    state.atlas.get_session(&id)
}
#[tauri::command]
pub fn session_create(
    state: State<AppState>,
    subject_id: String,
    patch: SessionPatch,
) -> R<Session> {
    state.atlas.create_session(&subject_id, patch, &ME)
}
#[tauri::command]
pub fn session_update(state: State<AppState>, id: String, patch: SessionPatch) -> R<Session> {
    state.atlas.update_session(&id, patch, &ME)
}
#[tauri::command]
pub fn session_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_session(&id, &ME)
}
#[tauri::command]
pub fn sessions_reorder(state: State<AppState>, ids: Vec<String>) -> R<()> {
    state.atlas.reorder_queue(&ids)
}
#[tauri::command]
pub fn session_courses(state: State<AppState>, id: String) -> R<Vec<Course>> {
    state.atlas.session_courses(&id)
}
#[tauri::command]
pub fn session_link_course(state: State<AppState>, id: String, page_id: String) -> R<()> {
    state.atlas.link_session_course(&id, &page_id)
}
#[tauri::command]
pub fn proposals_list(state: State<AppState>, subject_id: String) -> R<Vec<Proposal>> {
    state.atlas.list_proposals(&subject_id)
}
#[tauri::command]
pub fn proposal_add(state: State<AppState>, subject_id: String, text: String) -> R<Proposal> {
    state.atlas.add_proposal(&subject_id, &text, &ME)
}
#[tauri::command]
pub fn proposal_update(state: State<AppState>, id: String, status: Option<String>) -> R<()> {
    state.atlas.update_proposal(&id, status, None, None, &ME)
}
#[tauri::command]
pub fn proposal_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_proposal(&id)
}
#[tauri::command]
pub fn errors_list(
    state: State<AppState>,
    subject_id: String,
    include_resolved: Option<bool>,
) -> R<Vec<ErrorEntry>> {
    state
        .atlas
        .list_errors(&subject_id, include_resolved.unwrap_or(false))
}
#[tauri::command]
pub fn error_add(
    state: State<AppState>,
    subject_id: String,
    notion: String,
    wrong: String,
    correct: String,
    explanation: Option<String>,
) -> R<ErrorEntry> {
    state.atlas.add_error(
        &subject_id,
        &notion,
        &wrong,
        &correct,
        explanation,
        None,
        &ME,
    )
}
#[tauri::command]
pub fn error_resolve(state: State<AppState>, id: String, resolved: bool) -> R<()> {
    state.atlas.resolve_error(&id, resolved)
}
#[tauri::command]
pub fn notepad_list(
    state: State<AppState>,
    subject_id: String,
    include_done: Option<bool>,
) -> R<Vec<NoteItem>> {
    state
        .atlas
        .list_notepad(&subject_id, include_done.unwrap_or(false))
}
#[tauri::command]
pub fn notepad_add(
    state: State<AppState>,
    subject_id: String,
    text: String,
    kind: Option<String>,
) -> R<NoteItem> {
    state.atlas.add_note(&subject_id, &text, kind, &ME)
}
#[tauri::command]
pub fn notepad_update(
    state: State<AppState>,
    id: String,
    text: Option<String>,
    done: Option<bool>,
) -> R<()> {
    state.atlas.update_note(&id, text, done)
}
#[tauri::command]
pub fn notepad_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_note(&id)
}
#[tauri::command]
pub fn review_notions(state: State<AppState>, subject_id: String) -> R<Vec<ReviewNotion>> {
    state.atlas.list_review_notions(&subject_id)
}
#[tauri::command]
pub fn review_notion_add(state: State<AppState>, subject_id: String, notion: String) -> R<()> {
    state
        .atlas
        .add_review_notion(&subject_id, &notion)
        .map(|_| ())
}
#[tauri::command]
pub fn review_notion_done(state: State<AppState>, id: String) -> R<()> {
    state.atlas.review_notion_done(&id)
}
#[tauri::command]
pub fn assessments_list(state: State<AppState>, subject_id: String) -> R<Vec<Assessment>> {
    state.atlas.list_assessments(&subject_id)
}
#[tauri::command]
pub fn assessment_add(
    state: State<AppState>,
    subject_id: String,
    skill: String,
    level: String,
    justification: String,
    date: Option<String>,
) -> R<Assessment> {
    state
        .atlas
        .add_assessment(&subject_id, &skill, &level, &justification, date, None, &ME)
}
#[tauri::command]
pub fn learning_context(state: State<AppState>, subject_id: String) -> R<LearningContext> {
    state.atlas.learning_context(&subject_id)
}
#[tauri::command]
pub fn charter_get(state: State<AppState>) -> R<String> {
    state.atlas.charter()
}
#[tauri::command]
pub fn decks_list(state: State<AppState>, subject_id: Option<String>) -> R<Vec<Deck>> {
    state.atlas.list_decks(subject_id.as_deref())
}
#[tauri::command]
pub fn deck_create(state: State<AppState>, name: String, subject_id: Option<String>) -> R<Deck> {
    state.atlas.create_deck(&name, subject_id, None)
}
#[tauri::command]
pub fn deck_rename(state: State<AppState>, id: String, name: String) -> R<()> {
    state.atlas.rename_deck(&id, &name)
}
#[tauri::command]
pub fn deck_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_deck(&id)
}
#[tauri::command]
pub fn deck_for_page(state: State<AppState>, page_id: String) -> R<Option<Deck>> {
    state.atlas.deck_for_page(&page_id)
}
#[tauri::command]
pub fn deck_sync(
    state: State<AppState>,
    page_id: String,
    subject_id: Option<String>,
) -> R<SyncReport> {
    state.atlas.sync_deck_from_page(&page_id, subject_id)
}
#[tauri::command]
pub fn cards_of_deck(state: State<AppState>, deck_id: String) -> R<Vec<Card>> {
    state.atlas.deck_cards(&deck_id)
}
#[tauri::command]
pub fn card_add(
    state: State<AppState>,
    deck_id: String,
    front: String,
    back: String,
    example: Option<String>,
) -> R<Card> {
    state
        .atlas
        .add_flashcard(&deck_id, &front, &back, example, &ME)
}
#[tauri::command]
pub fn card_edit(
    state: State<AppState>,
    id: String,
    front: String,
    back: String,
    example: Option<String>,
) -> R<()> {
    state.atlas.edit_flashcard(&id, &front, &back, example)
}
#[tauri::command]
pub fn card_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_flashcard(&id)
}
#[tauri::command]
pub fn cards_due(
    state: State<AppState>,
    deck_id: Option<String>,
    limit: Option<u32>,
) -> R<Vec<Card>> {
    state
        .atlas
        .due_cards(deck_id.as_deref(), limit.unwrap_or(50))
}
#[tauri::command]
pub fn cards_due_count(state: State<AppState>) -> R<i64> {
    state.atlas.due_count()
}
#[tauri::command]
pub fn card_review(state: State<AppState>, id: String, knew: bool) -> R<Card> {
    state.atlas.review_card(&id, knew)
}
#[tauri::command]
pub fn books_list(state: State<AppState>) -> R<Vec<Book>> {
    state.atlas.list_books()
}
#[tauri::command]
pub fn book_get(state: State<AppState>, id: String) -> R<Book> {
    state.atlas.get_book(&id)
}
#[tauri::command]
pub fn book_create(
    state: State<AppState>,
    subject_id: Option<String>,
    input: BookInput,
) -> R<Book> {
    state.atlas.create_book(subject_id, input)
}
#[tauri::command]
pub fn book_update(state: State<AppState>, id: String, input: BookInput) -> R<Book> {
    state.atlas.update_book(&id, input)
}
#[tauri::command]
pub fn book_delete(state: State<AppState>, id: String) -> R<()> {
    state.atlas.delete_book(&id)
}
#[tauri::command]
pub fn chapters_list(state: State<AppState>, book_id: String) -> R<Vec<Chapter>> {
    state.atlas.list_chapters(&book_id)
}
#[tauri::command]
pub fn chapter_create(state: State<AppState>, book_id: String, title: String) -> R<Chapter> {
    state
        .atlas
        .create_chapter(&book_id, &title, None, None, &ME)
}
#[tauri::command]
pub fn chapter_for_page(state: State<AppState>, page_id: String) -> R<Option<Chapter>> {
    state.atlas.chapter_for_page(&page_id)
}
#[tauri::command]
pub fn chapter_status(state: State<AppState>, page_id: String, status: String) -> R<()> {
    state.atlas.set_chapter_status(&page_id, &status)
}

// ---------------------------------------------------------------- IA

use atlas_core::ai::{parse_report_text, report_format_help, AiAction, AiPermission};

#[tauri::command]
pub fn ai_permissions(state: State<AppState>) -> R<Vec<AiPermission>> {
    state.atlas.ai_permissions()
}
#[tauri::command]
pub fn ai_set_permission(state: State<AppState>, space: String, access: String) -> R<()> {
    state.atlas.set_ai_permission(&space, &access)
}
#[tauri::command]
pub fn ai_actions(state: State<AppState>, limit: Option<u32>) -> R<Vec<AiAction>> {
    state.atlas.list_ai_actions(limit.unwrap_or(200))
}
#[tauri::command]
pub fn ai_undo(state: State<AppState>, id: String) -> R<AiAction> {
    state.atlas.undo_ai_action(&id)
}
#[tauri::command]
pub fn ai_report_preview(state: State<AppState>, text: String) -> R<Vec<String>> {
    parse_report_text(&text)?.preview(&state.atlas)
}
#[tauri::command]
pub fn ai_report_import(state: State<AppState>, text: String) -> R<AiAction> {
    let report = parse_report_text(&text)?;
    let en = state.atlas.english()?;
    state.atlas.apply_session_report(
        &en.id,
        report,
        &atlas_core::actor::Actor::Ai("copier-coller".into()),
        "import",
    )
}
#[tauri::command]
pub fn ai_report_help() -> String {
    report_format_help()
}
#[tauri::command]
pub fn claude_status(state: State<AppState>) -> crate::claude::ClaudeStatus {
    crate::claude::status(&state.data_dir)
}
#[tauri::command]
pub fn claude_connect(state: State<AppState>) -> Result<crate::claude::ClaudeStatus, String> {
    crate::claude::connect(&state.data_dir)
}
#[tauri::command]
pub fn claude_disconnect(state: State<AppState>) -> Result<crate::claude::ClaudeStatus, String> {
    crate::claude::disconnect(&state.data_dir)
}

// ---------------------------------------------------------------- Exports et restauration

use atlas_core::export::ExportInfo;

#[tauri::command]
pub fn backup_restore(state: State<AppState>, file_name: String) -> R<BackupInfo> {
    state.atlas.restore_backup(&file_name)
}
#[tauri::command]
pub fn export_all(state: State<AppState>) -> R<ExportInfo> {
    state.atlas.export_all()
}
#[tauri::command]
pub fn export_page(state: State<AppState>, id: String) -> R<ExportInfo> {
    state.atlas.export_page_markdown(&id)
}
/// Montre un fichier d'Atlas dans l'Explorateur (seulement dans le dossier de données).
#[tauri::command]
pub fn reveal_path(app: AppHandle, state: State<AppState>, path: String) -> Result<(), String> {
    let p = std::path::PathBuf::from(&path);
    if !p.starts_with(state.atlas.data_dir()) {
        return Err("chemin hors du dossier d'Atlas".into());
    }
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| e.to_string())
}

/// Ouvre un fichier joint (PDF…) avec l'application habituelle de Windows.
#[tauri::command]
pub fn media_open(app: AppHandle, state: State<AppState>, file_name: String) -> Result<(), String> {
    let (path, _) = state
        .atlas
        .media_path(&file_name)
        .ok_or("fichier introuvable")?;
    app.opener()
        .open_path(path.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}
