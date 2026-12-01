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
