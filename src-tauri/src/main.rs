#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine;
use tauri::{Emitter, Manager, State, WindowEvent};

/// Guarda un archivo exportado con el diálogo nativo de Windows.
/// `data` llega en base64 para no serializar arrays enormes por el IPC.
#[tauri::command]
fn save_export(name: String, data: String) -> Result<Option<String>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| format!("Contenido inválido: {e}"))?;

    let path = rfd::FileDialog::new()
        .set_title("Guardar desde ASCII Studio")
        .set_file_name(&name)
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

#[derive(serde::Serialize)]
struct PickedFile {
    name: String,
    kind: String,
    data: String,
}

/// Abre el diálogo nativo de Windows desde el backend (siempre en primer plano)
/// y devuelve el archivo en base64 para reutilizar el flujo del frontend.
/// Se ejecuta fuera del hilo de la ventana para que el diálogo nunca bloquee
/// el WebView ni deje la promesa colgada.
#[tauri::command]
async fn pick_media(app: tauri::AppHandle, kind: String) -> Result<Option<PickedFile>, String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    tauri::async_runtime::spawn_blocking(move || pick_media_blocking(kind))
        .await
        .map_err(|error| format!("No se pudo abrir el diálogo: {error}"))?
}

fn pick_media_blocking(kind: String) -> Result<Option<PickedFile>, String> {
    let dialog = rfd::FileDialog::new().set_title("Abrir en ASCII Studio");
    let dialog = match kind.as_str() {
        "video" => dialog.add_filter("Vídeo", &["mp4", "webm", "mov", "m4v", "mkv", "ogv"]),
        "project" => dialog.add_filter("Proyecto ASCII Studio", &["json", "ascs"]),
        _ => dialog.add_filter("Imagen", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]),
    };
    let Some(path) = dialog.pick_file() else {
        return Ok(None);
    };
    let bytes = std::fs::read(&path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "archivo".to_string());
    Ok(Some(PickedFile {
        name,
        kind,
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
    }))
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
            pick_media,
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
