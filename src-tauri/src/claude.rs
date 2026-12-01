//! Mode serveur MCP (`atlas.exe --mcp`) et connexion à l'application Claude.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use atlas_core::mcp::McpServer;
use atlas_core::Atlas;
use serde::Serialize;
use serde_json::{json, Value};

pub const MCP_FLAG: &str = "--mcp";

/// Dossier de données hors de Tauri (mode serveur) : `ATLAS_DATA_DIR`, sinon `Documents\Atlas`.
fn data_dir_standalone() -> PathBuf {
    if let Some(dir) = std::env::var_os("ATLAS_DATA_DIR") {
        return PathBuf::from(dir);
    }
    dirs::document_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Atlas")
}

/// Boucle du serveur MCP : un message JSON par ligne sur l'entrée standard,
/// une réponse par ligne sur la sortie standard. Les journaux vont sur stderr.
pub fn run_mcp_server() {
    let dir = data_dir_standalone();
    let atlas = match Atlas::open(&dir) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Atlas : impossible d'ouvrir {} : {e}", dir.display());
            std::process::exit(1);
        }
    };
    eprintln!("Atlas MCP prêt ({})", dir.display());
    let mut server = McpServer::new(&atlas);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => server.handle(&msg),
            Err(e) => Some(
                json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("JSON invalide : {e}") } }),
            ),
        };
        if let Some(r) = reply {
            if writeln!(stdout, "{r}")
                .and_then(|_| stdout.flush())
                .is_err()
            {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------- Connexion à Claude

/// Dossiers de configuration possibles de l'application Claude.
fn claude_dirs() -> Vec<PathBuf> {
    let mut out = vec![];
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            out.push(PathBuf::from(appdata).join("Claude"));
        }
        // Version installée depuis le Microsoft Store : dossier virtualisé.
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            if let Ok(entries) = std::fs::read_dir(PathBuf::from(local).join("Packages")) {
                for e in entries.flatten() {
                    if e.file_name().to_string_lossy().starts_with("Claude_") {
                        out.push(e.path().join("LocalCache").join("Roaming").join("Claude"));
                    }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = dirs::home_dir() {
        out.push(home.join("Library/Application Support/Claude"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(cfg) = dirs::config_dir() {
        out.push(cfg.join("Claude"));
    }
    out
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeStatus {
    /// L'application Claude semble installée (dossier de configuration présent).
    pub installed: bool,
    /// Atlas est déclaré dans sa configuration, avec le bon programme.
    pub connected: bool,
    pub config_paths: Vec<String>,
    /// Bloc à copier à la main si besoin.
    pub manual_config: String,
}

fn entry(data_dir: &Path) -> Value {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "atlas.exe".into());
    json!({ "command": exe, "args": [MCP_FLAG], "env": { "ATLAS_DATA_DIR": data_dir.display().to_string() } })
}

fn read_config(path: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(json!({})),
        Ok(text) => serde_json::from_str(&text).map_err(|_| {
            format!(
                "Le fichier de configuration de Claude est illisible : {}",
                path.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("Lecture impossible de {} : {e}", path.display())),
    }
}

pub fn status(data_dir: &Path) -> ClaudeStatus {
    let dirs = claude_dirs();
    let wanted = entry(data_dir);
    let mut connected = false;
    let mut installed = false;
    let mut paths = vec![];
    for d in &dirs {
        if d.exists() {
            installed = true;
            let file = d.join("claude_desktop_config.json");
            paths.push(file.display().to_string());
            if let Ok(cfg) = read_config(&file) {
                if cfg.pointer("/mcpServers/atlas/command") == wanted.get("command") {
                    connected = true;
                }
            }
        }
    }
    ClaudeStatus {
        installed,
        connected,
        config_paths: paths,
        manual_config: serde_json::to_string_pretty(&json!({ "mcpServers": { "atlas": wanted } }))
            .unwrap_or_default(),
    }
}

/// Déclare Atlas dans la configuration de Claude (sans toucher au reste).
pub fn connect(data_dir: &Path) -> Result<ClaudeStatus, String> {
    let mut dirs: Vec<PathBuf> = claude_dirs().into_iter().filter(|d| d.exists()).collect();
    if dirs.is_empty() {
        // Claude n'a pas encore été lancé : on prépare la configuration à l'endroit habituel.
        let first = claude_dirs()
            .into_iter()
            .next()
            .ok_or("Dossier de configuration introuvable")?;
        std::fs::create_dir_all(&first).map_err(|e| e.to_string())?;
        dirs.push(first);
    }
    for d in dirs {
        let file = d.join("claude_desktop_config.json");
        let mut cfg = read_config(&file)?;
        if !cfg.is_object() {
            return Err(format!("Configuration inattendue dans {}", file.display()));
        }
        if file.exists() {
            let backup = d.join("claude_desktop_config.avant-atlas.json");
            if !backup.exists() {
                let _ = std::fs::copy(&file, &backup);
            }
        }
        if !cfg.get("mcpServers").is_some_and(|m| m.is_object()) {
            cfg["mcpServers"] = json!({});
        }
        cfg["mcpServers"]["atlas"] = entry(data_dir);
        let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
        std::fs::write(&file, text)
            .map_err(|e| format!("Écriture impossible dans {} : {e}", file.display()))?;
    }
    Ok(status(data_dir))
}

pub fn disconnect(data_dir: &Path) -> Result<ClaudeStatus, String> {
    for d in claude_dirs().into_iter().filter(|d| d.exists()) {
        let file = d.join("claude_desktop_config.json");
        let mut cfg = read_config(&file)?;
        if let Some(servers) = cfg.get_mut("mcpServers").and_then(|m| m.as_object_mut()) {
            if servers.remove("atlas").is_some() {
                let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
                std::fs::write(&file, text).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(status(data_dir))
}
