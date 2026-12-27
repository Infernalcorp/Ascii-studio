//! Entrada/salida: cargar imágenes y proyectos, y exportar en varios formatos.

use std::cell::RefCell;
use std::rc::Rc;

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

pub const VIDEO_IMPORT_CANCELLED: &str = "Análisis de vídeo cancelado";

/// Carga un vídeo local, lo decodifica con `<video>` + canvas y devuelve todos
/// sus fotogramas convertidos a celdas ASCII. No usa ffmpeg: WebView2 decodifica
/// los formatos que soporta Windows (H.264/MP4, WebM/VP9, etc.).
#[allow(clippy::too_many_arguments)]
pub fn load_video(
    file: File,
    settings: &ImportSettings,
    aspect: f32,
    fps: f64,
    cancel: impl Fn() -> bool + 'static,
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
    let cancel: Rc<dyn Fn() -> bool> = Rc::new(cancel);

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
        let cancel = cancel.clone();
        let name = name.clone();
        let settings = settings.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let duration = resolve_video_duration(&video, cancel.as_ref()).await;
            // Captura por seek: salta directamente a cada marca temporal en vez
            // de reproducir el vídeo en tiempo real. Es mucho más rápida.
            let mut result = if cancel() {
                Err(VIDEO_IMPORT_CANCELLED.into())
            } else {
                match duration {
                    Some(duration) => {
                        capture_video_frames(
                            &video,
                            &name,
                            &settings,
                            aspect,
                            fps,
                            duration,
                            progress.clone(),
                            cancel.as_ref(),
                        )
                        .await
                    }
                    None => Err("El vídeo no declara su duración".into()),
                }
            };
            // Respaldo para streams sin duración o seek no fiable.
            if !cancel() && result.as_ref().map(|clip| clip.frames.len()).unwrap_or(0) < 2 {
                result = capture_video_playback(
                    &video,
                    &name,
                    &settings,
                    aspect,
                    fps,
                    duration,
                    progress.clone(),
                    cancel.as_ref(),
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
async fn resolve_video_duration(
    video: &HtmlVideoElement,
    cancel: &dyn Fn() -> bool,
) -> Option<f64> {
    let duration = video.duration();
    if duration.is_finite() && duration > 0.0 {
        return Some(duration);
    }
    // Truco estándar: saltar muy lejos obliga al decodificador a calcularla.
    video.set_current_time(1e101);
    for _ in 0..90 {
        if cancel() {
            return None;
        }
        gloo_timers::future::TimeoutFuture::new(16).await;
        let value = video.duration();
        if value.is_finite() && value > 0.0 {
            video.set_current_time(0.0);
            return Some(value);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
async fn capture_video_frames(
    video: &HtmlVideoElement,
    name: &str,
    settings: &ImportSettings,
    aspect: f32,
    fps: f64,
    duration: f64,
    progress: ProgressFn,
    cancel: &dyn Fn() -> bool,
) -> Result<VideoClip, String> {
    let mut setup = prepare_capture(video, settings, aspect)?;
    let fps = fps.clamp(2.0, 30.0);
    let total = ((duration * fps).floor() as usize).clamp(1, MAX_VIDEO_FRAMES);

    let mut frames: Vec<Vec<Cell>> = Vec::with_capacity(total);
    let (mut cols, mut rows) = (0usize, 0usize);
    for i in 0..total {
        if cancel() {
            return Err(VIDEO_IMPORT_CANCELLED.into());
        }
        let t = (i as f64 / fps).min((duration - 0.001).max(0.0));
        video.set_current_time(t);
        wait_video_seek(video, cancel).await;
        if cancel() {
            return Err(VIDEO_IMPORT_CANCELLED.into());
        }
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
        frames,
    })
}

/// Alternativa para vídeos sin duración declarada: reproducir en silencio y
/// capturar a intervalos regulares hasta que termine o se agoten los frames.
#[allow(clippy::too_many_arguments)]
async fn capture_video_playback(
    video: &HtmlVideoElement,
    name: &str,
    settings: &ImportSettings,
    aspect: f32,
    fps: f64,
    duration: Option<f64>,
    progress: ProgressFn,
    cancel: &dyn Fn() -> bool,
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
        if cancel() {
            let _ = video.pause();
            return Err(VIDEO_IMPORT_CANCELLED.into());
        }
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
    if cancel() {
        return Err(VIDEO_IMPORT_CANCELLED.into());
    }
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
async fn wait_video_seek(video: &HtmlVideoElement, cancel: &dyn Fn() -> bool) {
    // Damos un tick para que el navegador marque `seeking` y luego sondeamos
    // cada 2 ms; el margen final deja pintar el fotograma solicitado.
    gloo_timers::future::TimeoutFuture::new(2).await;
    for _ in 0..900 {
        if cancel() || (!video.seeking() && video.ready_state() >= 2) {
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

const MAX_DOC_DIM: usize = 400;
const MAX_LAYERS: usize = 64;
const MAX_ANIM_OBJECTS: usize = 256;
const MAX_ANIM_FRAMES: usize = 600;
const MAX_OBJECT_CELLS: usize = 200_000;

/// Valida un proyecto no confiable antes de aplicarlo y normaliza ajustes.
pub fn validate_project(project: &mut ProjectFile) -> Result<(), String> {
    let doc = &project.doc;
    if doc.width < 4 || doc.height < 4 || doc.width > MAX_DOC_DIM || doc.height > MAX_DOC_DIM {
        return Err(format!(
            "Proyecto inválido: lienzo {}×{} fuera de rango (4–{MAX_DOC_DIM})",
            doc.width, doc.height
        ));
    }
    let cells = doc.width * doc.height;
    if doc.layers.is_empty() || doc.layers.len() > MAX_LAYERS {
        return Err(format!(
            "Proyecto inválido: {} capas (máximo {MAX_LAYERS})",
            doc.layers.len()
        ));
    }
    if doc.layers.iter().any(|layer| layer.cells.len() != cells) {
        return Err("Proyecto inválido: las celdas de una capa no coinciden con el lienzo".into());
    }
    if doc.active >= doc.layers.len() {
        return Err("Proyecto inválido: capa activa fuera de rango".into());
    }
    if let Some(anim) = project.anim.as_mut() {
        if anim.cols < 4 || anim.cols > MAX_DOC_DIM || anim.rows < 4 || anim.rows > MAX_DOC_DIM {
            return Err(format!(
                "Proyecto inválido: animación {}×{} fuera de rango",
                anim.cols, anim.rows
            ));
        }
        if anim.frames == 0 || anim.frames > MAX_ANIM_FRAMES {
            return Err(format!(
                "Proyecto inválido: {} fotogramas de animación (máximo {MAX_ANIM_FRAMES})",
                anim.frames
            ));
        }
        if !anim.fps.is_finite() || anim.fps <= 0.0 || anim.fps > 120.0 {
            return Err("Proyecto inválido: FPS de animación fuera de rango".into());
        }
        if anim.objects.len() > MAX_ANIM_OBJECTS {
            return Err(format!(
                "Proyecto inválido: {} objetos de animación (máximo {MAX_ANIM_OBJECTS})",
                anim.objects.len()
            ));
        }
        for object in &anim.objects {
            let rows = object.art.len();
            let cols = object.art.first().map(|row| row.len()).unwrap_or(0);
            if rows > MAX_DOC_DIM
                || cols > MAX_DOC_DIM
                || rows.saturating_mul(cols) > MAX_OBJECT_CELLS
            {
                return Err("Proyecto inválido: arte de objeto demasiado grande".into());
            }
            if object.art.iter().any(|row| row.len() != cols) {
                return Err("Proyecto inválido: arte de objeto con filas irregulares".into());
            }
            if object.keys.len() > 4096 {
                return Err("Proyecto inválido: demasiados keyframes en un objeto".into());
            }
        }
    }
    project.import.columns = project.import.columns.clamp(20, 160);
    if project.import.charset != usize::MAX
        && project.import.charset >= crate::engine::CHARSETS.len()
    {
        project.import.charset = 0;
    }
    if project.import.palette >= crate::engine::PALETTES.len() {
        project.import.palette = 0;
    }
    Ok(())
}

pub fn read_project(file: File, cb: impl FnOnce(Result<ProjectFile, String>) + 'static) {
    const MAX_PROJECT_BYTES: f64 = 64.0 * 1024.0 * 1024.0;
    if file.size() > MAX_PROJECT_BYTES {
        cb(Err("Proyecto demasiado grande (máximo 64 MB)".into()));
        return;
    }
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
            .map_err(|e| format!("Proyecto inválido: {e}"))
            .and_then(|mut project| {
                validate_project(&mut project)?;
                Ok(project)
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_project() -> ProjectFile {
        ProjectFile {
            app: APP_ID.into(),
            version: 2,
            doc: Doc::new(12, 8),
            import: ImportSettings::default(),
            charset: 0,
            anim: None,
        }
    }

    #[test]
    fn validate_project_accepts_valid_project() {
        let mut project = sample_project();
        assert!(validate_project(&mut project).is_ok());
    }

    #[test]
    fn validate_project_rejects_huge_canvas() {
        let mut project = sample_project();
        project.doc.width = 5000;
        assert!(validate_project(&mut project)
            .unwrap_err()
            .contains("lienzo"));
    }

    #[test]
    fn validate_project_rejects_mismatched_layer_cells() {
        let mut project = sample_project();
        project.doc.layers[0].cells.pop();
        assert!(validate_project(&mut project).is_err());
    }

    #[test]
    fn validate_project_rejects_too_many_frames() {
        let mut project = sample_project();
        let mut anim = AnimDoc::new(16, 12);
        anim.frames = 10_000;
        project.anim = Some(anim);
        assert!(validate_project(&mut project)
            .unwrap_err()
            .contains("fotogramas"));
    }

    #[test]
    fn validate_project_clamps_import_settings() {
        let mut project = sample_project();
        project.import.columns = 99_999;
        project.import.charset = 9_999;
        project.import.palette = 9_999;
        validate_project(&mut project).unwrap();
        assert_eq!(project.import.columns, 160);
        assert_eq!(project.import.charset, 0);
        assert_eq!(project.import.palette, 0);
    }
}
