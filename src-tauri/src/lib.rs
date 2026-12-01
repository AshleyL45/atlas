mod commands;

use std::path::PathBuf;
use std::sync::Arc;

use atlas_core::Atlas;
use tauri::http::{Response, StatusCode};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

pub struct AppState {
    pub atlas: Arc<Atlas>,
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

fn close_to_tray(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .and_then(|s| s.atlas.setting("closeToTray").ok().flatten())
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Une seule instance : relancer Atlas ramène simplement la fenêtre.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ))
        .plugin(tauri_plugin_opener::init())
        // Images et pièces jointes : atlas://localhost/media/<fichier>
        // (http://atlas.localhost/media/<fichier> sous Windows).
        .register_uri_scheme_protocol("atlas", |ctx, request| {
            let not_found = || Response::builder().status(StatusCode::NOT_FOUND).body(Vec::new()).unwrap();
            let Some(state) = ctx.app_handle().try_state::<AppState>() else { return not_found() };
            let path = request.uri().path();
            let Some(file) = path.strip_prefix("/media/") else { return not_found() };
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
            let atlas = Arc::new(Atlas::open(data_dir(&handle))?);
            app.manage(AppState { atlas: atlas.clone() });

            // Sauvegarde quotidienne, en arrière-plan.
            std::thread::spawn(move || {
                let _ = atlas.daily_backup_if_needed();
            });

            // Icône dans la zone de notification.
            let open = MenuItem::with_id(app, "open", "Ouvrir Atlas", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &PredefinedMenuItem::separator(app)?, &quit])?;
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
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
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
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'Atlas");
}
