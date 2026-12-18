//! Entrada/salida: cargar imágenes y proyectos, y exportar en varios formatos.

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    Blob, BlobPropertyBag, CanvasRenderingContext2d, File, FileReader, HtmlCanvasElement,
    HtmlImageElement, HtmlVideoElement, ImageData,
};

use crate::anim::AnimDoc;
use crate::editor::Editor;
use crate::engine::{self, ImportSettings};
use crate::model::{Cell, Doc};
use crate::video::VideoClip;

/// Fotogramas máximos que se capturan de un vídeo. Suficiente para un clip
/// corto sin disparar el uso de memoria del WebAssembly.
const MAX_VIDEO_FRAMES: usize = 300;

type ProgressFn = Rc<RefCell<Box<dyn FnMut(usize, usize)>>>;

pub const APP_ID: &str = "infernal-ascii-studio";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

pub fn tauri_available() -> bool {
    web_sys::window()
        .and_then(|w| {
            let win: &JsValue = w.as_ref();
            let tauri = js_sys::Reflect::get(win, &JsValue::from_str("__TAURI__")).ok()?;
            if tauri.is_undefined() || tauri.is_null() {
                return None;
            }
            let core = js_sys::Reflect::get(&tauri, &JsValue::from_str("core")).ok()?;
            if core.is_undefined() || core.is_null() {
                return None;
            }
            let invoke = js_sys::Reflect::get(&core, &JsValue::from_str("invoke")).ok()?;
            Some(invoke.is_function())
        })
        .unwrap_or(false)
}

pub const PICK_CANCELLED: &str = "__cancelled__";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(
        event: &str,
        handler: &Closure<dyn FnMut(JsValue)>,
    ) -> Result<JsValue, JsValue>;
}

/// Avisa al backend de si hay cambios sin guardar para el cierre seguro.
pub fn set_native_dirty(dirty: bool) {
    if !tauri_available() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let args = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &args,
            &JsValue::from_str("dirty"),
            &JsValue::from_bool(dirty),
        );
        let _ = tauri_invoke("set_dirty", args.into()).await;
    });
}

/// Confirma el cierre aunque haya cambios sin guardar.
pub fn confirm_close() {
    if !tauri_available() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let _ = tauri_invoke("confirm_close", JsValue::UNDEFINED).await;
    });
}

/// Escucha la petición de cierre de la ventana (cuando hay cambios sin guardar).
pub fn listen_close_requested(cb: impl Fn() + 'static) {
    if !tauri_available() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let handler = Closure::<dyn FnMut(JsValue)>::new(move |_| cb());
        let _ = tauri_listen("app://close-requested", &handler).await;
        // El listener vive toda la sesión.
        handler.forget();
    });
}

fn mime_for_name(name: &str) -> String {
    let lower = name.to_lowercase();
    let mime = if lower.ends_with(".mp4") {
        "video/mp4"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if lower.ends_with(".ogv") {
        "video/ogg"
    } else if lower.ends_with(".json") || lower.ends_with(".ascs") {
        "application/json"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".bmp") {
        "image/bmp"
    } else {
        "image/png"
    };
    mime.to_string()
}

/// Abre el diálogo nativo del backend Tauri y entrega el archivo como `File`
/// para reutilizar exactamente el mismo flujo que el input del navegador.
pub fn pick_native_file(kind: &str, cb: impl FnOnce(Result<File, String>) + 'static) {
    let kind = kind.to_string();
    wasm_bindgen_futures::spawn_local(async move {
        let args = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&args, &JsValue::from_str("kind"), &JsValue::from_str(&kind));
        match tauri_invoke("pick_media", args.into()).await {
            Ok(value) => {
                if value.is_null() || value.is_undefined() {
                    cb(Err(PICK_CANCELLED.to_string()));
                    return;
                }
                let name = js_sys::Reflect::get(&value, &JsValue::from_str("name"))
                    .ok()
                    .and_then(|field| field.as_string())
                    .unwrap_or_else(|| "archivo".to_string());
                let data = js_sys::Reflect::get(&value, &JsValue::from_str("data"))
                    .ok()
                    .and_then(|field| field.as_string())
                    .unwrap_or_default();
                let bytes = match base64::engine::general_purpose::STANDARD.decode(data.as_bytes())
                {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        cb(Err(format!("Archivo inválido: {error}")));
                        return;
                    }
                };
                let array = js_sys::Uint8Array::from(bytes.as_slice());
                let parts = js_sys::Array::new();
                parts.push(&array);
                let options = web_sys::FilePropertyBag::new();
                options.set_type(&mime_for_name(&name));
                match web_sys::File::new_with_u8_array_sequence_and_options(&parts, &name, &options)
                {
                    Ok(file) => cb(Ok(file)),
                    Err(_) => cb(Err("No se pudo preparar el archivo".into())),
                }
            }
            Err(error) => cb(Err(format!(
                "No se pudo abrir el diálogo: {}",
                error.as_string().unwrap_or_default()
            ))),
        }
    });
}

#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub app: String,
    pub version: u32,
    pub doc: Doc,
    pub import: ImportSettings,
    pub charset: usize,
    #[serde(default)]
    pub anim: Option<AnimDoc>,
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

pub fn download_bytes(name: &str, mime: &str, bytes: &[u8]) {
    if tauri_available() {
        use base64::Engine;
        let name = name.to_string();
        let fallback_name = name.clone();
        let fallback_mime = mime.to_string();
        let fallback_bytes = bytes.to_vec();
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        wasm_bindgen_futures::spawn_local(async move {
            let args = js_sys::Object::new();
            let _ =
                js_sys::Reflect::set(&args, &JsValue::from_str("name"), &JsValue::from_str(&name));
            let _ = js_sys::Reflect::set(
                &args,
                &JsValue::from_str("data"),
                &JsValue::from_str(&encoded),
            );
            match tauri_invoke("save_export", args.into()).await {
                Ok(path) => {
                    if let Some(path) = path.as_string() {
                        web_sys::console::log_1(&JsValue::from_str(&format!("Guardado en {path}")));
                    }
                }
                Err(e) => {
                    web_sys::console::error_1(&e);
                    // Si el comando nativo falla, no dejamos al usuario sin archivo:
                    // caemos al guardado del navegador/WebView.
                    download_blob(&fallback_name, &fallback_mime, fallback_bytes);
                }
            }
        });
        return;
    }
    download_blob(name, mime, bytes.to_vec());
}

fn download_blob(name: &str, mime: &str, bytes: Vec<u8>) {
    let Some(doc) = document() else { return };
    let arr = js_sys::Uint8Array::from(bytes.as_slice());
    let parts = js_sys::Array::new();
    parts.push(&arr);
    let opts = BlobPropertyBag::new();
    opts.set_type(mime);
    let Ok(blob) = Blob::new_with_u8_array_sequence_and_options(parts.as_ref(), &opts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    let Ok(a) = doc.create_element("a") else {
        return;
    };
    let a: web_sys::HtmlAnchorElement = a.unchecked_into();
    a.set_href(&url);
    a.set_download(name);
    a.style().set_property("display", "none").ok();
    if let Some(body) = doc.body() {
        body.append_child(&a).ok();
    }
    a.click();
    a.remove();
    let _ = web_sys::Url::revoke_object_url(&url);
}

pub fn download_text(name: &str, mime: &str, text: &str) {
    download_bytes(name, mime, text.as_bytes());
}

pub fn load_image(
    file: File,
    cb: impl FnOnce(Result<(ImageData, u32, u32, String), String>) + 'static,
) {
    let name = file.name();
    let Some(doc) = document() else {
        cb(Err("Sin documento".into()));
        return;
    };
    let blob: &Blob = file.unchecked_ref();
    let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else {
        cb(Err("No se pudo leer el archivo".into()));
        return;
    };
    let Ok(img) = HtmlImageElement::new() else {
        cb(Err("No se pudo crear la imagen".into()));
        return;
    };
    img.set_cross_origin(Some("anonymous"));
    let img2 = img.clone();
    let url2 = url.clone();
    let cb = Rc::new(RefCell::new(Some(cb)));
    let cb2 = cb.clone();
    let onload = Closure::once(move || {
        let nw = img2.natural_width();
        let nh = img2.natural_height();
        if nw == 0 || nh == 0 {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("La imagen está vacía".into()));
            }
            let _ = web_sys::Url::revoke_object_url(&url2);
            return;
        }
        // Limitamos el lado mayor para mantener el editor fluido.
        let max_side = 2600.0f64;
        let scale = (max_side / nw.max(nh) as f64).min(1.0);
        let dw = ((nw as f64 * scale).round() as u32).max(1);
        let dh = ((nh as f64 * scale).round() as u32).max(1);
        let Ok(canvas) = doc.create_element("canvas") else {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("No se pudo preparar el lienzo".into()));
            }
            return;
        };
        let canvas: HtmlCanvasElement = canvas.unchecked_into();
        canvas.set_width(dw);
        canvas.set_height(dh);
        let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("No hay contexto 2D".into()));
            }
            return;
        };
        let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("No hay contexto 2D".into()));
            }
            return;
        };
        ctx.draw_image_with_html_image_element_and_dw_and_dh(&img2, 0.0, 0.0, dw as f64, dh as f64)
            .ok();
        let data = ctx.get_image_data(0.0, 0.0, dw as f64, dh as f64).ok();
        let _ = web_sys::Url::revoke_object_url(&url2);
        if let Some(cb) = cb2.borrow_mut().take() {
            match data {
                Some(data) => cb(Ok((data, dw, dh, name))),
                None => cb(Err("No se pudieron leer los píxeles".into())),
            }
        }
    });
    img.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();
    let img3 = img.clone();
    let err = Closure::once(move || {
        img3.remove();
    });
    img.set_onerror(Some(err.as_ref().unchecked_ref()));
    err.forget();
    img.set_src(&url);
}

/// Carga un vídeo local, lo decodifica con `<video>` + canvas y devuelve todos
/// sus fotogramas convertidos a celdas ASCII. No usa ffmpeg: WebView2 decodifica
/// los formatos que soporta Windows (H.264/MP4, WebM/VP9, etc.).
pub fn load_video(
    file: File,
    settings: &ImportSettings,
    aspect: f32,
    fps: f64,
    on_progress: impl FnMut(usize, usize) + 'static,
    cb: impl FnOnce(Result<VideoClip, String>) + 'static,
) {
    let name = file.name();
    let Some(doc) = document() else {
        cb(Err("Sin documento".into()));
        return;
    };
    let blob: &Blob = file.unchecked_ref();
    let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else {
        cb(Err("No se pudo leer el archivo".into()));
        return;
    };
    let Ok(el) = doc.create_element("video") else {
        cb(Err("No se pudo crear el reproductor".into()));
        return;
    };
    let Ok(video) = el.dyn_into::<HtmlVideoElement>() else {
        cb(Err("No se pudo crear el reproductor".into()));
        return;
    };
    video.set_muted(true);
    video.set_preload("auto");
    video.set_src(&url);
    video.style().set_property("position", "fixed").ok();
    video.style().set_property("left", "-10000px").ok();
    video.style().set_property("top", "0").ok();
    video.style().set_property("width", "2px").ok();
    if let Some(body) = doc.body() {
        body.append_child(&video).ok();
    }

    let settings = settings.clone();
    let progress: ProgressFn = Rc::new(RefCell::new(Box::new(on_progress)));
    let done = Rc::new(RefCell::new(Some(cb)));

    let video_meta = video.clone();
    let url_meta = url.clone();
    let done_meta = done.clone();
    let progress_meta = progress.clone();
    let on_meta = Closure::<dyn FnMut()>::new(move || {
        if done_meta.borrow().is_none() {
            return;
        }
        let video = video_meta.clone();
        let url = url_meta.clone();
        let done = done_meta.clone();
        let progress = progress_meta.clone();
        let name = name.clone();
        let settings = settings.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let duration = resolve_video_duration(&video).await;
            // Captura por seek: salta directamente a cada marca temporal en vez
            // de reproducir el vídeo en tiempo real. Es mucho más rápida.
            let mut result = match duration {
                Some(duration) => {
                    capture_video_frames(
                        &video,
                        &name,
                        &settings,
                        aspect,
                        fps,
                        duration,
                        progress.clone(),
                    )
                    .await
                }
                None => Err("El vídeo no declara su duración".into()),
            };
            // Respaldo para streams sin duración o seek no fiable.
            if result.as_ref().map(|clip| clip.frames.len()).unwrap_or(0) < 2 {
                result = capture_video_playback(
                    &video,
                    &name,
                    &settings,
                    aspect,
                    fps,
                    duration,
                    progress.clone(),
                )
                .await;
            }
            cleanup_video(&video, &url);
            if let Some(cb) = done.borrow_mut().take() {
                cb(result);
            }
        });
    });
    video.set_onloadedmetadata(Some(on_meta.as_ref().unchecked_ref()));
    on_meta.forget();

    let video_err = video.clone();
    let url_err = url.clone();
    let done_err = done;
    let on_err = Closure::<dyn FnMut()>::new(move || {
        if done_err.borrow().is_none() {
            return;
        }
        cleanup_video(&video_err, &url_err);
        if let Some(cb) = done_err.borrow_mut().take() {
            cb(Err(
                "No se pudo decodificar el vídeo. Prueba con MP4 (H.264) o WebM.".into(),
            ));
        }
    });
    video.set_onerror(Some(on_err.as_ref().unchecked_ref()));
    on_err.forget();
}

/// Devuelve la duración del vídeo forzando el escaneo de metadatos cuando el
/// contenedor no la declara (habitual en WebM grabados en streaming).
async fn resolve_video_duration(video: &HtmlVideoElement) -> Option<f64> {
    let duration = video.duration();
    if duration.is_finite() && duration > 0.0 {
        return Some(duration);
    }
    // Truco estándar: saltar muy lejos obliga al decodificador a calcularla.
    video.set_current_time(1e101);
    for _ in 0..90 {
        gloo_timers::future::TimeoutFuture::new(16).await;
        let value = video.duration();
        if value.is_finite() && value > 0.0 {
            video.set_current_time(0.0);
            return Some(value);
        }
    }
    None
}

async fn capture_video_frames(
    video: &HtmlVideoElement,
    name: &str,
    settings: &ImportSettings,
    aspect: f32,
    fps: f64,
    duration: f64,
    progress: ProgressFn,
) -> Result<VideoClip, String> {
    let mut setup = prepare_capture(video, settings, aspect)?;
    let fps = fps.clamp(2.0, 30.0);
    let total = ((duration * fps).floor() as usize).clamp(1, MAX_VIDEO_FRAMES);

    let mut frames: Vec<Vec<Cell>> = Vec::with_capacity(total);
    let (mut cols, mut rows) = (0usize, 0usize);
    for i in 0..total {
        let t = (i as f64 / fps).min((duration - 0.001).max(0.0));
        video.set_current_time(t);
        wait_video_seek(video).await;
        let (cells, c, r) = capture_frame(&mut setup, video)?;
        if cells.is_empty() {
            continue;
        }
        cols = c;
        rows = r;
        frames.push(cells);
        if let Ok(mut progress) = progress.try_borrow_mut() {
            (*progress)(i + 1, total);
        }
    }
    if frames.is_empty() {
        return Err("No se pudo capturar ningún fotograma".into());
    }
    Ok(VideoClip {
        name: video_base_name(name),
        cols,
        rows,
        fps,
        duration,
        frames,
    })
}

/// Alternativa para vídeos sin duración declarada: reproducir en silencio y
/// capturar a intervalos regulares hasta que termine o se agoten los frames.
async fn capture_video_playback(
    video: &HtmlVideoElement,
    name: &str,
    settings: &ImportSettings,
    aspect: f32,
    fps: f64,
    duration: Option<f64>,
    progress: ProgressFn,
) -> Result<VideoClip, String> {
    let mut setup = prepare_capture(video, settings, aspect)?;
    let fps = fps.clamp(2.0, 30.0);
    let total = duration
        .map(|value| ((value * fps).floor() as usize).clamp(1, MAX_VIDEO_FRAMES))
        .unwrap_or(MAX_VIDEO_FRAMES);
    video.set_current_time(0.0);
    let _ = video.play();
    gloo_timers::future::TimeoutFuture::new(120).await;

    let mut frames: Vec<Vec<Cell>> = Vec::new();
    let (mut cols, mut rows) = (0usize, 0usize);
    let delay = (1000.0 / fps).round().max(16.0) as u32;
    for _ in 0..total {
        if video.ended() {
            break;
        }
        if let Ok((cells, c, r)) = capture_frame(&mut setup, video) {
            if !cells.is_empty() {
                cols = c;
                rows = r;
                frames.push(cells);
                if let Ok(mut progress) = progress.try_borrow_mut() {
                    (*progress)(frames.len(), total);
                }
            }
        }
        if let Some(value) = duration {
            if video.current_time() >= value - 0.001 {
                break;
            }
        }
        gloo_timers::future::TimeoutFuture::new(delay).await;
    }
    let _ = video.pause();
    if frames.is_empty() {
        return Err("El vídeo no se pudo reproducir para capturar fotogramas".into());
    }
    let captured_duration = duration.unwrap_or(frames.len() as f64 / fps);
    // Si la captura en tiempo real no alcanzó el fps objetivo, guardamos el fps
    // real para que la reproducción mantenga la duración correcta.
    let effective_fps = (frames.len() as f64 / captured_duration.max(0.001)).clamp(2.0, fps);
    Ok(VideoClip {
        name: video_base_name(name),
        cols,
        rows,
        fps: effective_fps,
        duration: captured_duration,
        frames,
    })
}

struct CaptureSetup {
    ctx: CanvasRenderingContext2d,
    glyphs: engine::GlyphSet,
    cw: u32,
    ch: u32,
    settings: ImportSettings,
    aspect: f32,
}

fn prepare_capture(
    video: &HtmlVideoElement,
    settings: &ImportSettings,
    aspect: f32,
) -> Result<CaptureSetup, String> {
    let vw = video.video_width();
    let vh = video.video_height();
    if vw == 0 || vh == 0 {
        return Err("El vídeo no tiene imagen decodificable".into());
    }
    let mut settings = settings.clone();
    settings.columns = settings.columns.clamp(20, 160);
    // Rasterizar a resolución de rejilla (no a 720p): la conversión ASCII
    // procesa ~50 veces menos píxeles por fotograma y la captura es fluida.
    let cw = settings.columns;
    let ch = (((cw as f64) * (vh as f64 / vw as f64)).round().max(2.0)) as u32;

    let Some(doc) = document() else {
        return Err("Sin documento".into());
    };
    let canvas = doc
        .create_element("canvas")
        .map_err(|_| "No se pudo crear el lienzo".to_string())?;
    let canvas: HtmlCanvasElement = canvas.unchecked_into();
    canvas.set_width(cw);
    canvas.set_height(ch);
    // Este lienzo es offscreen y se lee con getImageData en cada fotograma:
    // willReadFrequently evita la lectura síncrona de GPU (mucho más lento).
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &opts,
        &JsValue::from_str("willReadFrequently"),
        &JsValue::TRUE,
    );
    let opts: JsValue = opts.into();
    let ctx = canvas
        .get_context_with_context_options("2d", &opts)
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
        .ok_or("No hay contexto 2D")?;
    let glyphs = engine::GlyphSet::build(&engine::charset_chars(&settings));
    Ok(CaptureSetup {
        ctx,
        glyphs,
        cw,
        ch,
        settings,
        aspect,
    })
}

fn capture_frame(
    setup: &mut CaptureSetup,
    video: &HtmlVideoElement,
) -> Result<(Vec<Cell>, usize, usize), String> {
    setup
        .ctx
        .draw_image_with_html_video_element_and_dw_and_dh(
            video,
            0.0,
            0.0,
            setup.cw as f64,
            setup.ch as f64,
        )
        .map_err(|_| "No se pudo dibujar el fotograma".to_string())?;
    let data = setup
        .ctx
        .get_image_data(0.0, 0.0, setup.cw as f64, setup.ch as f64)
        .map_err(|_| "No se pudieron leer los píxeles".to_string())?;
    let converted = engine::convert_image(&data, &setup.settings, &setup.glyphs, setup.aspect);
    Ok((converted.cells, converted.cols, converted.rows))
}

/// Espera a que el `seek` del vídeo termine y haya un fotograma decodificado.
async fn wait_video_seek(video: &HtmlVideoElement) {
    // Damos un tick para que el navegador marque `seeking` y luego sondeamos
    // cada 2 ms; el margen final deja pintar el fotograma solicitado.
    gloo_timers::future::TimeoutFuture::new(2).await;
    for _ in 0..900 {
        if !video.seeking() && video.ready_state() >= 2 {
            break;
        }
        gloo_timers::future::TimeoutFuture::new(2).await;
    }
    gloo_timers::future::TimeoutFuture::new(2).await;
}

fn cleanup_video(video: &HtmlVideoElement, url: &str) {
    // Quita los handlers antes de tocar `src`: cambiar la fuente puede emitir
    // `error`/`emptied` y esos closures ya no deben dispararse.
    video.set_onloadedmetadata(None);
    video.set_onerror(None);
    let _ = video.pause();
    video.set_src("");
    if let Some(body) = document().and_then(|d| d.body()) {
        body.remove_child(video.unchecked_ref()).ok();
    }
    let _ = web_sys::Url::revoke_object_url(url);
}

fn video_base_name(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or("video");
    match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => "video".to_string(),
    }
}

pub fn read_project(file: File, cb: impl FnOnce(Result<ProjectFile, String>) + 'static) {
    let Ok(reader) = FileReader::new() else {
        cb(Err("No se pudo leer el proyecto".into()));
        return;
    };
    let reader2 = reader.clone();
    let cb = Rc::new(RefCell::new(Some(cb)));
    let cb2 = cb.clone();
    let onload = Closure::once(move || {
        let text = reader2
            .result()
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        let parsed = serde_json::from_str::<ProjectFile>(&text)
            .map_err(|e| format!("Proyecto inválido: {e}"));
        if let Some(cb) = cb2.borrow_mut().take() {
            cb(parsed);
        }
    });
    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();
    let _ = reader.read_as_text(&file);
}

pub fn project_json(ed: &Editor) -> Result<String, String> {
    let project = ProjectFile {
        app: APP_ID.into(),
        version: 2,
        doc: ed.doc.clone(),
        import: ed.import.clone(),
        charset: ed.import.charset,
        anim: ed.anim.clone(),
    };
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

pub fn save_project(ed: &Editor) {
    match project_json(ed) {
        Ok(text) => {
            let name = format!("{}.ascs.json", safe_name(&ed.doc.name));
            download_text(&name, "application/json", &text);
        }
        Err(e) => {
            web_sys::console::error_1(&JsValue::from_str(&e));
        }
    }
}

pub fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c: char| c.is_whitespace() || c == '-' || c == '_');
    if trimmed.is_empty() {
        "ascii-studio".into()
    } else {
        trimmed.to_string()
    }
}

pub fn composite_cell(doc: &Doc, x: usize, y: usize) -> Cell {
    doc.composite(x, y).unwrap_or_default()
}

pub fn export_txt(ed: &Editor) {
    let doc = &ed.doc;
    let mut out = String::new();
    for y in 0..doc.height {
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            if cell.a == 0 {
                out.push(' ');
            } else {
                out.push(cell.ch);
            }
        }
        out.push('\n');
    }
    download_text(&format!("{}.txt", safe_name(&doc.name)), "text/plain", &out);
}

pub fn export_ansi(ed: &Editor) {
    let doc = &ed.doc;
    let mut out = String::new();
    for y in 0..doc.height {
        let mut last: Option<[u8; 3]> = None;
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            if cell.a == 0 {
                out.push(' ');
                continue;
            }
            if last != Some(cell.fg) {
                out.push_str(&format!(
                    "\x1b[38;2;{};{};{}m",
                    cell.fg[0], cell.fg[1], cell.fg[2]
                ));
                last = Some(cell.fg);
            }
            out.push(cell.ch);
        }
        out.push_str("\x1b[0m\n");
    }
    download_text(&format!("{}.ans", safe_name(&doc.name)), "text/plain", &out);
}

pub fn html_export(ed: &Editor) -> (String, String) {
    let doc = &ed.doc;
    let mut body = String::new();
    for y in 0..doc.height {
        let mut run_color: Option<[u8; 3]> = None;
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            let visible = cell.a > 0 && cell.ch != ' ';
            let color = cell.fg;
            if visible && run_color != Some(color) {
                if run_color.is_some() {
                    body.push_str("</span>");
                }
                body.push_str(&format!(
                    "<span style=\"color:#{:02x}{:02x}{:02x}\">",
                    color[0], color[1], color[2]
                ));
                run_color = Some(color);
            } else if !visible && run_color.is_some() {
                body.push_str("</span>");
                run_color = None;
            }
            if !visible {
                body.push(' ');
            } else {
                match cell.ch {
                    '<' => body.push_str("&lt;"),
                    '>' => body.push_str("&gt;"),
                    '&' => body.push_str("&amp;"),
                    _ => body.push(cell.ch),
                }
            }
        }
        if run_color.is_some() {
            body.push_str("</span>");
        }
        body.push('\n');
    }
    let html = format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title>\n<style>\nbody{{margin:0;background:#0b0b0b;display:flex;justify-content:center;padding:24px}}\npre{{font:12px/1.2 \"JetBrains Mono\",Consolas,monospace;color:#fff;margin:0}}\n</style></head><body><pre>{body}</pre></body></html>\n",
        title = escape_html(&doc.name)
    );
    let file = format!("{}.html", safe_name(&doc.name));
    (file, html)
}

pub fn export_html(ed: &Editor) {
    let (file, html) = html_export(ed);
    download_text(&file, "text/html", &html);
}

pub fn export_svg(ed: &Editor) {
    let doc = &ed.doc;
    let cw = 8usize;
    let ch = 12usize;
    let w = doc.width * cw;
    let h = doc.height * ch;
    let mut body = String::new();
    body.push_str(&format!(
        "<rect width=\"{w}\" height=\"{h}\" fill=\"#{:02x}{:02x}{:02x}\"/>\n",
        doc.bg[0], doc.bg[1], doc.bg[2]
    ));
    body.push_str("<g font-family=\"JetBrains Mono, Consolas, monospace\" font-size=\"11\" dominant-baseline=\"middle\">\n");
    for y in 0..doc.height {
        let mut runs: Vec<(String, [u8; 3], usize)> = Vec::new();
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            if cell.a == 0 || cell.ch == ' ' {
                runs.push((" ".into(), [255, 255, 255], x));
            } else {
                runs.push((escape_xml(cell.ch), cell.fg, x));
            }
        }
        // Agrupa celdas contiguas del mismo color en un solo <tspan>.
        let mut i = 0;
        while i < runs.len() {
            let color = runs[i].1;
            let mut text = String::new();
            let start = runs[i].2;
            while i < runs.len() && runs[i].1 == color {
                text.push_str(&runs[i].0);
                i += 1;
            }
            if text.trim().is_empty() {
                continue;
            }
            body.push_str(&format!(
                "<tspan x=\"{}\" y=\"{}\" fill=\"#{:02x}{:02x}{:02x}\">{}</tspan>\n",
                start * cw,
                y * ch + ch / 2 + 1,
                color[0],
                color[1],
                color[2],
                text
            ));
        }
    }
    body.push_str("</g>\n");
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{body}</svg>\n"
    );
    download_text(
        &format!("{}.svg", safe_name(&doc.name)),
        "image/svg+xml",
        &svg,
    );
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_xml(c: char) -> String {
    match c {
        '&' => "&amp;".into(),
        '<' => "&lt;".into(),
        '>' => "&gt;".into(),
        '"' => "&quot;".into(),
        '\'' => "&apos;".into(),
        _ => c.to_string(),
    }
}

pub fn export_png(
    ed: &Editor,
    scale: u32,
    transparent: bool,
    cb: impl FnOnce(Result<(), String>) + 'static,
) {
    let Some(canvas) = crate::render::render_doc_canvas(&ed.doc, scale, transparent) else {
        cb(Err("No se pudo dibujar el documento".into()));
        return;
    };
    let name = format!("{}.png", safe_name(&ed.doc.name));
    canvas_to_png(canvas, move |bytes| {
        download_bytes(&name, "image/png", &bytes);
        cb(Ok(()));
    });
}

/// Exporta todos los fotogramas del vídeo como GIF animado. La escala se elige
/// para que el GIF no supere ~560 px de ancho.
pub fn export_gif(ed: &Editor) -> Result<String, String> {
    let clip = ed.video.as_ref().ok_or("No hay vídeo cargado")?;
    let frames_len = ed.video_len();
    if frames_len == 0 {
        return Err("El vídeo no tiene fotogramas".into());
    }
    let base_w = clip.cols * engine::GW;
    let scale = (560usize / base_w.max(1)).clamp(1, 2) as u32;
    let width = (base_w * scale as usize).max(1) as u16;
    let height = (clip.rows * engine::GH * scale as usize).max(1) as u16;
    let delay = ((100.0 / clip.fps.max(1.0)).round() as u16).max(2);

    let mut out: Vec<u8> = Vec::new();
    {
        let mut encoder =
            gif::Encoder::new(&mut out, width, height, &[]).map_err(|e| format!("GIF: {e}"))?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| format!("GIF: {e}"))?;
        for index in 0..frames_len {
            let Some((cells, cols, rows)) = ed.video_cells_at(index) else {
                continue;
            };
            let mut doc = Doc::new(cols, rows);
            doc.bg = ed.import.bg;
            if let Some(layer) = doc.active_layer_mut() {
                layer.cells = cells;
            }
            let canvas = crate::render::render_doc_canvas(&doc, scale, false)
                .ok_or("No se pudo dibujar un fotograma")?;
            let ctx = canvas
                .get_context("2d")
                .ok()
                .flatten()
                .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
                .ok_or("No hay contexto 2D")?;
            let data = ctx
                .get_image_data(0.0, 0.0, width as f64, height as f64)
                .map_err(|_| "No se pudieron leer los píxeles del GIF".to_string())?;
            let mut rgba = data.data();
            let mut frame = gif::Frame::from_rgba_speed(width, height, &mut rgba, 30);
            frame.delay = delay;
            encoder
                .write_frame(&frame)
                .map_err(|e| format!("GIF: {e}"))?;
        }
    }

    let name = format!("{}.gif", safe_name(&clip.name));
    download_bytes(&name, "image/gif", &out);
    Ok(name)
}

/// Escritor compartido para que el GIF se pueda generar por lotes sin bloquear
/// la interfaz: el encoder escribe en este buffer propiedad de un `Rc`.
struct GifSink(Rc<RefCell<Vec<u8>>>);

impl std::io::Write for GifSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Exporta el GIF del vídeo por lotes, cediendo el hilo entre fotogramas para
/// que la UI siga respondiendo y muestre el progreso.
pub fn export_gif_async(
    ed: Rc<RefCell<Editor>>,
    mut progress: impl FnMut(usize, usize) + 'static,
    cb: impl FnOnce(Result<String, String>) + 'static,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let result = export_gif_task(ed, &mut progress).await;
        cb(result);
    });
}

async fn export_gif_task(
    ed: Rc<RefCell<Editor>>,
    progress: &mut impl FnMut(usize, usize),
) -> Result<String, String> {
    let (frames_len, width, height, delay, scale, name) = {
        let ed = ed.borrow();
        let clip = ed.video.as_ref().ok_or("No hay vídeo cargado")?;
        let frames_len = ed.video_len();
        if frames_len == 0 {
            return Err("El vídeo no tiene fotogramas".into());
        }
        let base_w = clip.cols * engine::GW;
        let scale = (560usize / base_w.max(1)).clamp(1, 2) as u32;
        let width = (base_w * scale as usize).max(1) as u16;
        let height = (clip.rows * engine::GH * scale as usize).max(1) as u16;
        let delay = ((100.0 / clip.fps.max(1.0)).round() as u16).max(2);
        (
            frames_len,
            width,
            height,
            delay,
            scale,
            safe_name(&clip.name),
        )
    };

    let sink = Rc::new(RefCell::new(Vec::<u8>::new()));
    {
        let mut encoder = gif::Encoder::new(GifSink(sink.clone()), width, height, &[])
            .map_err(|e| format!("GIF: {e}"))?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| format!("GIF: {e}"))?;
        for index in 0..frames_len {
            let canvas = {
                let ed = ed.borrow();
                ed.video_cells_at(index).and_then(|(cells, cols, rows)| {
                    let mut doc = Doc::new(cols, rows);
                    doc.bg = ed.import.bg;
                    if let Some(layer) = doc.active_layer_mut() {
                        layer.cells = cells;
                    }
                    crate::render::render_doc_canvas(&doc, scale, false)
                })
            };
            if let Some(canvas) = canvas {
                let ctx = canvas
                    .get_context("2d")
                    .ok()
                    .flatten()
                    .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
                    .ok_or("No hay contexto 2D")?;
                let data = ctx
                    .get_image_data(0.0, 0.0, width as f64, height as f64)
                    .map_err(|_| "No se pudieron leer los píxeles del GIF".to_string())?;
                let mut rgba = data.data();
                let mut frame = gif::Frame::from_rgba_speed(width, height, &mut rgba, 30);
                frame.delay = delay;
                encoder
                    .write_frame(&frame)
                    .map_err(|e| format!("GIF: {e}"))?;
            }
            if index % 2 == 0 {
                gloo_timers::future::TimeoutFuture::new(0).await;
            }
            if index % 10 == 0 {
                progress(index + 1, frames_len);
            }
        }
    }

    let bytes = sink.borrow().clone();
    let file = format!("{name}.gif");
    download_bytes(&file, "image/gif", &bytes);
    Ok(file)
}

/// Versión por lotes del GIF de animación.
pub fn export_anim_gif_async(
    ed: Rc<RefCell<Editor>>,
    mut progress: impl FnMut(usize, usize) + 'static,
    cb: impl FnOnce(Result<String, String>) + 'static,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let result = export_anim_gif_task(ed, &mut progress).await;
        cb(result);
    });
}

async fn export_anim_gif_task(
    ed: Rc<RefCell<Editor>>,
    progress: &mut impl FnMut(usize, usize),
) -> Result<String, String> {
    let (frames_len, cols, rows, width, height, delay, scale, name) = {
        let ed = ed.borrow();
        let anim = ed.anim.as_ref().ok_or("No hay proyecto de animación")?;
        if anim.objects.is_empty() {
            return Err("Añade al menos un objeto a la animación".into());
        }
        if anim.len() > 300 {
            return Err("Máximo 300 fotogramas para GIF; baja la duración".into());
        }
        let base_w = anim.cols * engine::GW;
        let scale = (620usize / base_w.max(1)).clamp(1, 3) as u32;
        let width = (base_w * scale as usize).max(1) as u16;
        let height = (anim.rows * engine::GH * scale as usize).max(1) as u16;
        let delay = ((100.0 / anim.fps.max(1.0)).round() as u16).max(2);
        (
            anim.len(),
            anim.cols,
            anim.rows,
            width,
            height,
            delay,
            scale,
            safe_name(&anim.name),
        )
    };

    let sink = Rc::new(RefCell::new(Vec::<u8>::new()));
    {
        let mut encoder = gif::Encoder::new(GifSink(sink.clone()), width, height, &[])
            .map_err(|e| format!("GIF: {e}"))?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| format!("GIF: {e}"))?;
        for index in 0..frames_len {
            let (cells, bg) = {
                let ed = ed.borrow();
                match ed.anim.as_ref() {
                    Some(anim) => (anim.compose(index), anim.bg),
                    None => return Err("No hay proyecto de animación".into()),
                }
            };
            let mut doc = Doc::new(cols, rows);
            doc.bg = bg;
            if let Some(layer) = doc.active_layer_mut() {
                layer.cells = cells;
            }
            let Some(canvas) = crate::render::render_doc_canvas(&doc, scale, false) else {
                continue;
            };
            let ctx = canvas
                .get_context("2d")
                .ok()
                .flatten()
                .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
                .ok_or("No hay contexto 2D")?;
            let data = ctx
                .get_image_data(0.0, 0.0, width as f64, height as f64)
                .map_err(|_| "No se pudieron leer los píxeles del GIF".to_string())?;
            let mut rgba = data.data();
            let mut frame = gif::Frame::from_rgba_speed(width, height, &mut rgba, 30);
            frame.delay = delay;
            encoder
                .write_frame(&frame)
                .map_err(|e| format!("GIF: {e}"))?;
            if index % 2 == 0 {
                gloo_timers::future::TimeoutFuture::new(0).await;
            }
            if index % 10 == 0 {
                progress(index + 1, frames_len);
            }
        }
    }

    let bytes = sink.borrow().clone();
    let file = format!("{name}.gif");
    download_bytes(&file, "image/gif", &bytes);
    Ok(file)
}

/// Exporta toda la animación (objetos + glifos) como GIF.
pub fn export_anim_gif(ed: &Editor) -> Result<String, String> {
    let anim = ed.anim.as_ref().ok_or("No hay proyecto de animación")?;
    if anim.objects.is_empty() {
        return Err("Añade al menos un objeto a la animación".into());
    }
    if anim.len() > 300 {
        return Err("Máximo 300 fotogramas para GIF; baja la duración".into());
    }
    let base_w = anim.cols * engine::GW;
    let scale = (620usize / base_w.max(1)).clamp(1, 3) as u32;
    let width = (base_w * scale as usize).max(1) as u16;
    let height = (anim.rows * engine::GH * scale as usize).max(1) as u16;
    let delay = ((100.0 / anim.fps.max(1.0)).round() as u16).max(2);

    let mut out: Vec<u8> = Vec::new();
    {
        let mut encoder =
            gif::Encoder::new(&mut out, width, height, &[]).map_err(|e| format!("GIF: {e}"))?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| format!("GIF: {e}"))?;
        for index in 0..anim.len() {
            let cells = anim.compose(index);
            let mut doc = Doc::new(anim.cols, anim.rows);
            doc.bg = anim.bg;
            if let Some(layer) = doc.active_layer_mut() {
                layer.cells = cells;
            }
            let canvas = crate::render::render_doc_canvas(&doc, scale, false)
                .ok_or("No se pudo dibujar un fotograma")?;
            let ctx = canvas
                .get_context("2d")
                .ok()
                .flatten()
                .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
                .ok_or("No hay contexto 2D")?;
            let data = ctx
                .get_image_data(0.0, 0.0, width as f64, height as f64)
                .map_err(|_| "No se pudieron leer los píxeles del GIF".to_string())?;
            let mut rgba = data.data();
            let mut frame = gif::Frame::from_rgba_speed(width, height, &mut rgba, 30);
            frame.delay = delay;
            encoder
                .write_frame(&frame)
                .map_err(|e| format!("GIF: {e}"))?;
        }
    }

    let name = format!("{}.gif", safe_name(&anim.name));
    download_bytes(&name, "image/gif", &out);
    Ok(name)
}

/// Graba la animación a WebM con `captureStream` + `MediaRecorder`, sin ffmpeg.
pub fn export_anim_webm(ed: &Editor, cb: impl FnOnce(Result<String, String>) + 'static) {
    use web_sys::{BlobEvent, MediaRecorder, MediaRecorderOptions};

    let Some(anim) = ed.anim.as_ref() else {
        cb(Err("No hay proyecto de animación".into()));
        return;
    };
    if anim.objects.is_empty() {
        cb(Err("Añade al menos un objeto a la animación".into()));
        return;
    }
    if anim.len() > 600 {
        cb(Err("Máximo 600 fotogramas por grabación".into()));
        return;
    }
    let cols = anim.cols;
    let rows = anim.rows;
    let fps = anim.fps.max(1.0);
    let bg = anim.bg;
    let name = anim.name.clone();
    let frames: Vec<Vec<Cell>> = (0..anim.len()).map(|f| anim.compose(f)).collect();

    let base_w = cols * engine::GW;
    let scale = (640usize / base_w.max(1)).clamp(1, 3) as u32;
    let Some(canvas) = crate::render::anim_canvas(cols, rows, scale) else {
        cb(Err("No se pudo crear el canvas".into()));
        return;
    };
    if !crate::render::draw_cells_canvas(&canvas, &frames[0], cols, rows, bg, scale) {
        cb(Err("No se pudo dibujar el primer fotograma".into()));
        return;
    }
    let Ok(stream) = canvas.capture_stream_with_frame_request_rate(fps) else {
        cb(Err("WebView2 no permite capturar el canvas".into()));
        return;
    };
    let options = MediaRecorderOptions::new();
    let Ok(recorder) =
        MediaRecorder::new_with_media_stream_and_media_recorder_options(&stream, &options)
    else {
        cb(Err("MediaRecorder no está disponible".into()));
        return;
    };
    if recorder.start_with_time_slice(250).is_err() {
        cb(Err("No se pudo iniciar la grabación".into()));
        return;
    }

    let chunks: Rc<RefCell<Vec<Blob>>> = Rc::new(RefCell::new(Vec::new()));
    let chunks_data = chunks.clone();
    let on_data = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
        if let Some(blob) = event.data() {
            chunks_data.borrow_mut().push(blob);
        }
    });
    recorder.set_ondataavailable(Some(on_data.as_ref().unchecked_ref()));
    on_data.forget();

    let pending = Rc::new(RefCell::new(Some(cb)));
    let chunks_stop = chunks.clone();
    let pending_stop = pending.clone();
    let on_stop = Closure::once(move || {
        let parts = chunks_stop.borrow().clone();
        let pending = pending_stop.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let mut bytes: Vec<u8> = Vec::new();
            for part in parts {
                if let Ok(buffer) = wasm_bindgen_futures::JsFuture::from(part.array_buffer()).await
                {
                    let array = js_sys::Uint8Array::new(&buffer);
                    let mut chunk = vec![0u8; array.length() as usize];
                    array.copy_to(&mut chunk);
                    bytes.extend_from_slice(&chunk);
                }
            }
            let result = if bytes.is_empty() {
                Err("La grabación quedó vacía".into())
            } else {
                let file = format!("{}.webm", safe_name(&name));
                download_bytes(&file, "video/webm", &bytes);
                Ok(file)
            };
            if let Some(cb) = pending.borrow_mut().take() {
                cb(result);
            }
        });
    });
    recorder.set_onstop(Some(on_stop.as_ref().unchecked_ref()));
    on_stop.forget();

    let recorder_draw = recorder.clone();
    wasm_bindgen_futures::spawn_local(async move {
        for cells in frames {
            let _ = crate::render::draw_cells_canvas(&canvas, &cells, cols, rows, bg, scale);
            let delay = (1000.0 / fps).round().max(16.0) as u32;
            gloo_timers::future::TimeoutFuture::new(delay).await;
        }
        // Margen para que el último fotograma llegue al codificador.
        gloo_timers::future::TimeoutFuture::new(180).await;
        let _ = recorder_draw.stop();
    });
}

fn canvas_to_png(canvas: HtmlCanvasElement, cb: impl FnOnce(Vec<u8>) + 'static) {
    let cb = Rc::new(RefCell::new(Some(cb)));
    let cb2 = cb.clone();
    let closure = Closure::once(move |blob: Option<Blob>| {
        let Some(blob) = blob else { return };
        let fut = wasm_bindgen_futures::JsFuture::from(blob.array_buffer());
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(buf) = fut.await {
                let arr = js_sys::Uint8Array::new(&buf);
                let mut bytes = vec![0u8; arr.length() as usize];
                arr.copy_to(&mut bytes);
                if let Some(cb) = cb2.borrow_mut().take() {
                    cb(bytes);
                }
            }
        });
    });
    canvas.to_blob(closure.as_ref().unchecked_ref()).ok();
    closure.forget();
}

pub fn copy_ascii(ed: &Editor) {
    let doc = &ed.doc;
    let mut out = String::new();
    for y in 0..doc.height {
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            out.push(if cell.a == 0 { ' ' } else { cell.ch });
        }
        out.push('\n');
    }
    if let Some(win) = web_sys::window() {
        let clip = win.navigator().clipboard();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(clip.write_text(&out)).await;
        });
    }
}

pub fn import_settings_json(settings: &ImportSettings) -> String {
    serde_json::to_string_pretty(settings).unwrap_or_default()
}

pub fn color_hex(c: [u8; 3]) -> String {
    engine::hex(c)
}
