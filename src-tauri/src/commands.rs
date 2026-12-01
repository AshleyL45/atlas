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
pub fn pages_list(state: State<AppState>, space: String, include_deleted: Option<bool>) -> R<Vec<PageSummary>> {
    state.atlas.list_pages(&space, include_deleted.unwrap_or(false))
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
pub fn pages_search(state: State<AppState>, query: String, limit: Option<u32>) -> R<Vec<SearchHit>> {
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
            if let Some(b) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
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
pub fn habit_create(state: State<AppState>, name: String, icon: Option<String>, schedule: Option<Schedule>) -> R<Habit> {
    state.atlas.create_habit(&name, icon, schedule.unwrap_or(Schedule::Daily), &ME)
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
pub fn day_note_set(state: State<AppState>, date: String, text: String, mood: Option<String>) -> R<DayNote> {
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
    state.atlas.upcoming_events(chrono::Local::now().naive_local(), limit.unwrap_or(5))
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
