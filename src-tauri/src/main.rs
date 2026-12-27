#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine;
use tauri::{Emitter, Manager, State, WindowEvent};

/// Deja el nombre propuesto como un nombre de archivo plano y seguro.
fn safe_export_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "ascii-studio".into()
    } else {
        trimmed.chars().take(180).collect()
    }
}

/// Guarda un archivo exportado con el diálogo nativo de Windows.
/// `data` llega en base64 para no serializar arrays enormes por el IPC.
#[tauri::command]
fn save_export(name: String, data: String) -> Result<Option<String>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| format!("Contenido inválido: {e}"))?;

    let path = rfd::FileDialog::new()
        .set_title("Guardar desde ASCII Studio")
        .set_file_name(safe_export_name(&name))
        .save_file();

    let Some(path) = path else {
        return Ok(None);
    };
    std::fs::write(&path, bytes).map_err(|e| format!("No se pudo escribir el archivo: {e}"))?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Default)]
struct CloseState {
    dirty: AtomicBool,
    allow: AtomicBool,
}

#[tauri::command]
fn set_dirty(state: State<'_, CloseState>, dirty: bool) {
    state.dirty.store(dirty, Ordering::Relaxed);
    if !dirty {
        state.allow.store(false, Ordering::Relaxed);
    }
}

#[tauri::command]
fn confirm_close(app: tauri::AppHandle, state: State<'_, CloseState>) {
    state.allow.store(true, Ordering::Relaxed);
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .manage(CloseState::default())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<CloseState>();
                if state.dirty.load(Ordering::Relaxed) && !state.allow.load(Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = window.emit("app://close-requested", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            save_export,
            app_version,
            set_dirty,
            confirm_close
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar ASCII Studio");
}
