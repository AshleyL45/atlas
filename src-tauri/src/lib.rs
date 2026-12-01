mod claude;
mod commands;

use std::path::PathBuf;
use std::sync::Arc;

use atlas_core::Atlas;
use tauri::http::{Response, StatusCode};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

pub struct AppState {
    pub atlas: Arc<Atlas>,
    pub data_dir: PathBuf,
}

/// Argument passé par le lancement automatique au démarrage de Windows :
/// Atlas démarre alors réduit dans la zone de notification.
const MINIMIZED_FLAG: &str = "--minimized";

/// Dossier de données : `Documents\Atlas` par défaut.
/// La variable d'environnement `ATLAS_DATA_DIR` permet d'en utiliser un autre
/// (utile pour des données de démonstration, jamais mélangées aux vraies).
fn data_dir(app: &AppHandle) -> PathBuf {
    if let Some(dir) = std::env::var_os("ATLAS_DATA_DIR") {
        return PathBuf::from(dir);
    }
    app.path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .expect("aucun dossier utilisateur disponible")
        .join("Atlas")
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn setting_bool(app: &AppHandle, key: &str, default: bool) -> bool {
    app.try_state::<AppState>()
        .and_then(|s| s.atlas.setting(key).ok().flatten())
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

/// Texte d'un rappel : « Aujourd'hui à 14:30 · Cabinet du Dr Martin ».
fn reminder_body(r: &atlas_core::agenda::DueReminder, today: chrono::NaiveDate) -> String {
    let when = atlas_core::agenda::parse_when(&r.start).ok();
    let day = when.map(|w| w.date());
    let day_txt = match day {
        Some(d) if d == today => "Aujourd’hui".to_string(),
        Some(d) if d == today.succ_opt().unwrap_or(today) => "Demain".to_string(),
        Some(d) => {
            let w = atlas_core::agenda::weekday_fr(d);
            let mut c = w.chars();
            let cap: String = c
                .next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default();
            format!("{cap} {}", atlas_core::daily::french_date(d))
        }
        None => String::new(),
    };
    let mut body = if r.all_day {
        day_txt
    } else {
        format!(
            "{day_txt} à {}",
            when.map(|w| w.format("%H:%M").to_string())
                .unwrap_or_default()
        )
    };
    if let Some(l) = r.location.as_deref().filter(|l| !l.trim().is_empty()) {
        body.push_str(" · ");
        body.push_str(l);
    }
    body
}

/// Rappel quotidien de révision (facultatif) : une notification par jour, à
/// l'heure choisie, seulement s'il y a des cartes à revoir.
fn review_reminder(app: &AppHandle, atlas: &Atlas) {
    if !setting_bool(app, "reviewReminder", false) {
        return;
    }
    let now = chrono::Local::now();
    let time = atlas
        .setting("reviewReminderTime")
        .ok()
        .flatten()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| "18:00".into());
    let today = now.format("%Y-%m-%d").to_string();
    let last = atlas
        .setting("reviewReminderLast")
        .ok()
        .flatten()
        .and_then(|v| v.as_str().map(String::from));
    if now.format("%H:%M").to_string() < time || last.as_deref() == Some(today.as_str()) {
        return;
    }
    let _ = atlas.set_setting("reviewReminderLast", &serde_json::Value::String(today));
    if let Ok(n) = atlas.due_count() {
        if n > 0 {
            let body = if n == 1 {
                "1 carte vous attend, quand vous voulez.".to_string()
            } else {
                format!("{n} cartes vous attendent, quand vous voulez.")
            };
            let _ = app
                .notification()
                .builder()
                .title("Petite révision ?")
                .body(body)
                .show();
        }
    }
}

/// Vérifie les rappels toutes les 30 secondes, tant qu'Atlas tourne
/// (y compris réduit près de l'horloge).
fn start_reminder_loop(app: AppHandle, atlas: Arc<Atlas>) {
    std::thread::spawn(move || loop {
        review_reminder(&app, &atlas);
        if setting_bool(&app, "remindersEnabled", true) {
            let now = chrono::Local::now().naive_local();
            if let Ok(due) = atlas.take_due_reminders(now) {
                for r in due {
                    let _ = app
                        .notification()
                        .builder()
                        .title(&r.title)
                        .body(reminder_body(&r, now.date()))
                        .show();
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(30));
    });
}

fn close_to_tray(app: &AppHandle) -> bool {
    setting_bool(app, "closeToTray", true)
}

/// Surveille les écritures faites par l'IA depuis un autre processus (serveur
/// MCP) et prévient l'interface pour qu'elle se rafraîchisse.
fn start_ai_watcher(app: AppHandle, atlas: Arc<Atlas>) {
    std::thread::spawn(move || {
        let mut last = atlas.ai_marker().unwrap_or_default();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Ok(now) = atlas.ai_marker() {
                if now != last {
                    last = now;
                    let _ = app.emit("external-change", ());
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `atlas.exe --mcp` : serveur pour l'application Claude, sans fenêtre.
    if std::env::args().any(|a| a == claude::MCP_FLAG) {
        claude::run_mcp_server();
        return;
    }
    tauri::Builder::default()
        // Une seule instance : relancer Atlas ramène simplement la fenêtre.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app)
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        // Images et pièces jointes : atlas://localhost/media/<fichier>
        // (http://atlas.localhost/media/<fichier> sous Windows).
        .register_uri_scheme_protocol("atlas", |ctx, request| {
            let not_found = || {
                Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(Vec::new())
                    .unwrap()
            };
            let Some(state) = ctx.app_handle().try_state::<AppState>() else {
                return not_found();
            };
            let path = request.uri().path();
            let Some(file) = path.strip_prefix("/media/") else {
                return not_found();
            };
            match state.atlas.media_path(file) {
                Some((p, mime)) => match std::fs::read(p) {
                    Ok(bytes) => Response::builder()
                        .header("Content-Type", mime)
                        .header("Cache-Control", "max-age=31536000, immutable")
                        .header("X-Content-Type-Options", "nosniff")
                        .body(bytes)
                        .unwrap(),
                    Err(_) => not_found(),
                },
                None => not_found(),
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = data_dir(&handle);
            let atlas = Arc::new(Atlas::open(&dir)?);
            app.manage(AppState {
                atlas: atlas.clone(),
                data_dir: dir,
            });
            let _ = atlas.seed_default_habits();
            let _ = atlas.seed_culture_defaults();
            let _ = atlas.seed_template_card();
            let _ = atlas.seed_theme_bank();
            let _ = atlas.seed_subjects();
            let _ = atlas.seed_english_from_notion();
            start_reminder_loop(handle.clone(), atlas.clone());
            start_ai_watcher(handle.clone(), atlas.clone());

            // Capture rapide depuis n'importe où : Ctrl+Alt+N.
            let capture = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN);
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(move |app, shortcut, event| {
                        if shortcut == &capture && event.state() == ShortcutState::Pressed {
                            show_main(app);
                            let _ = app.emit("quick-capture", ());
                        }
                    })
                    .build(),
            )?;
            let _ = app.global_shortcut().register(capture);

            // Sauvegarde quotidienne, en arrière-plan.
            std::thread::spawn(move || {
                let _ = atlas.daily_backup_if_needed();
            });

            // Icône dans la zone de notification.
            let open = MenuItem::with_id(app, "open", "Ouvrir Atlas", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu =
                Menu::with_items(app, &[&open, &PredefinedMenuItem::separator(app)?, &quit])?;
            let mut tray = TrayIconBuilder::with_id("atlas")
                .tooltip("Atlas")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let minimized = std::env::args().any(|a| a == MINIMIZED_FLAG);
            if !minimized {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && close_to_tray(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::open_data_dir,
            commands::settings_get,
            commands::settings_set,
            commands::pages_list,
            commands::pages_recent,
            commands::page_get,
            commands::page_create,
            commands::page_update,
            commands::page_trash,
            commands::page_restore,
            commands::page_delete_forever,
            commands::pages_search,
            commands::page_versions,
            commands::page_restore_version,
            commands::media_save,
            commands::backup_now,
            commands::backups_list,
            commands::habits_list,
            commands::habit_create,
            commands::habit_update,
            commands::day_view,
            commands::habit_set_done,
            commands::done_entries,
            commands::day_note_set,
            commands::day_note_page,
            commands::stats,
            commands::inbox_list,
            commands::inbox_add,
            commands::inbox_update,
            commands::inbox_delete,
            commands::inbox_move,
            commands::events_between,
            commands::events_upcoming,
            commands::event_create,
            commands::event_update,
            commands::event_delete,
            commands::domains_list,
            commands::domain_create,
            commands::domain_rename,
            commands::domain_delete,
            commands::statuses_list,
            commands::status_create,
            commands::status_update,
            commands::status_delete,
            commands::cards_list,
            commands::card_get,
            commands::card_create,
            commands::card_update,
            commands::pages_relate,
            commands::pages_unrelate,
            commands::pages_related,
            commands::pages_backlinks,
            commands::pages_find,
            commands::theme_categories,
            commands::theme_category_create,
            commands::theme_category_update,
            commands::theme_category_delete,
            commands::themes_list,
            commands::theme_add,
            commands::theme_update,
            commands::theme_delete,
            commands::theme_random,
            commands::theme_explore,
            commands::themes_import,
            commands::themes_search,
            commands::page_duplicate,
            commands::theme_category_delete_all,
            commands::subjects_list,
            commands::subject_english,
            commands::subject_create,
            commands::subject_update,
            commands::courses_list,
            commands::course_get,
            commands::course_create,
            commands::course_update,
            commands::sessions_list,
            commands::session_get,
            commands::session_create,
            commands::session_update,
            commands::session_delete,
            commands::sessions_reorder,
            commands::session_courses,
            commands::session_link_course,
            commands::proposals_list,
            commands::proposal_add,
            commands::proposal_update,
            commands::proposal_delete,
            commands::errors_list,
            commands::error_add,
            commands::error_resolve,
            commands::notepad_list,
            commands::notepad_add,
            commands::notepad_update,
            commands::notepad_delete,
            commands::review_notions,
            commands::review_notion_add,
            commands::review_notion_done,
            commands::assessments_list,
            commands::assessment_add,
            commands::learning_context,
            commands::charter_get,
            commands::decks_list,
            commands::deck_create,
            commands::deck_rename,
            commands::deck_delete,
            commands::deck_for_page,
            commands::deck_sync,
            commands::cards_of_deck,
            commands::card_add,
            commands::card_edit,
            commands::card_delete,
            commands::cards_due,
            commands::cards_due_count,
            commands::card_review,
            commands::books_list,
            commands::book_get,
            commands::book_create,
            commands::book_update,
            commands::book_delete,
            commands::chapters_list,
            commands::chapter_create,
            commands::chapter_for_page,
            commands::chapter_status,
            commands::ai_permissions,
            commands::ai_set_permission,
            commands::ai_actions,
            commands::ai_undo,
            commands::ai_report_preview,
            commands::ai_report_import,
            commands::ai_report_help,
            commands::claude_status,
            commands::claude_connect,
            commands::claude_disconnect,
            commands::backup_restore,
            commands::export_all,
            commands::export_page,
            commands::reveal_path,
            commands::media_open,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'Atlas");
}
