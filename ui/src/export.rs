//! Exportadores: PNG, TXT, HTML, SVG, ANSI, GIF (vídeo y animación), WebM
//! (WebCodecs + muxer propio), portapapeles ASCII y sus utilidades.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Blob, CanvasRenderingContext2d, HtmlCanvasElement};

use crate::editor::Editor;
use crate::engine;
use crate::io::{download_bytes, download_text, safe_name};
use crate::model::{Cell, Doc, Rgb};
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

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = VideoEncoder)]
    type JsVideoEncoder;

    #[wasm_bindgen(constructor, catch)]
    fn new_encoder(init: &js_sys::Object) -> Result<JsVideoEncoder, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn configure(this: &JsVideoEncoder, config: &js_sys::Object) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch, js_name = encode)]
    fn encode_frame(
        this: &JsVideoEncoder,
        frame: &JsVideoFrame,
        options: &js_sys::Object,
    ) -> Result<(), JsValue>;

    #[wasm_bindgen(method)]
    fn flush(this: &JsVideoEncoder) -> js_sys::Promise;

    #[wasm_bindgen(method, getter, js_name = encodeQueueSize)]
    fn encode_queue_size(this: &JsVideoEncoder) -> u32;

    #[wasm_bindgen(method, js_name = close)]
    fn close_encoder(this: &JsVideoEncoder);

    #[wasm_bindgen(js_name = VideoFrame)]
    type JsVideoFrame;

    #[wasm_bindgen(constructor, catch)]
    fn new_frame(
        canvas: &HtmlCanvasElement,
        init: &js_sys::Object,
    ) -> Result<JsVideoFrame, JsValue>;

    #[wasm_bindgen(method, js_name = close)]
    fn close_frame(this: &JsVideoFrame);
}

#[derive(Clone)]
struct EncodedFrame {
    data: Vec<u8>,
    keyframe: bool,
    timestamp_us: f64,
}

fn js_set(obj: &js_sys::Object, key: &str, value: &JsValue) -> bool {
    js_sys::Reflect::set(obj, &JsValue::from_str(key), value).is_ok()
}

fn js_get(obj: &JsValue, key: &str) -> Option<JsValue> {
    js_sys::Reflect::get(obj, &JsValue::from_str(key)).ok()
}

fn js_error_text(value: &JsValue, fallback: &str) -> String {
    js_get(value, "message")
        .and_then(|v| v.as_string())
        .or_else(|| value.as_string())
        .unwrap_or_else(|| fallback.to_string())
}

/// Tamaño EBML (VINT) codificado en el mínimo número de bytes posible.
fn ebml_vint_size(len: usize) -> Vec<u8> {
    if len < 0x7F {
        vec![0x80 | len as u8]
    } else if len < 0x3FFF {
        vec![0x40 | (len >> 8) as u8, (len & 0xFF) as u8]
    } else if len < 0x1F_FFFF {
        vec![
            0x20 | (len >> 16) as u8,
            ((len >> 8) & 0xFF) as u8,
            (len & 0xFF) as u8,
        ]
    } else if len < 0x0FFF_FFFF {
        vec![
            0x10 | (len >> 24) as u8,
            ((len >> 16) & 0xFF) as u8,
            ((len >> 8) & 0xFF) as u8,
            (len & 0xFF) as u8,
        ]
    } else {
        let l = len as u64;
        vec![
            0x08 | ((l >> 32) & 0xFF) as u8,
            ((l >> 24) & 0xFF) as u8,
            ((l >> 16) & 0xFF) as u8,
            ((l >> 8) & 0xFF) as u8,
            (l & 0xFF) as u8,
        ]
    }
}

fn ebml_elem(id: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(id.len() + 8 + data.len());
    out.extend_from_slice(id);
    out.extend_from_slice(&ebml_vint_size(data.len()));
    out.extend_from_slice(data);
    out
}

fn ebml_uint(id: &[u8], value: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut v = value;
    loop {
        bytes.insert(0, (v & 0xFF) as u8);
        v >>= 8;
        if v == 0 {
            break;
        }
    }
    ebml_elem(id, &bytes)
}

fn ebml_str(id: &[u8], value: &str) -> Vec<u8> {
    ebml_elem(id, value.as_bytes())
}

fn ebml_float(id: &[u8], value: f64) -> Vec<u8> {
    ebml_elem(id, &value.to_be_bytes())
}

fn ebml_join(children: &[Vec<u8>]) -> Vec<u8> {
    let total: usize = children.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(total);
    for child in children {
        out.extend_from_slice(child);
    }
    out
}

/// Empaqueta fotogramas VP8 (WebCodecs) en un WebM reproducible por
/// navegadores, VLC y editores, con Info, Tracks, Clusters y Cues.
fn mux_webm(frames: &[EncodedFrame], width: u32, height: u32, frame_ms: f64) -> Vec<u8> {
    let ebml = ebml_elem(
        &[0x1A, 0x45, 0xDF, 0xA3],
        &ebml_join(&[
            ebml_uint(&[0x42, 0x86], 1), // EBMLVersion
            ebml_uint(&[0x42, 0xF7], 1), // EBMLReadVersion
            ebml_uint(&[0x42, 0xF2], 4), // EBMLMaxIDLength
            ebml_uint(&[0x42, 0xF3], 8), // EBMLMaxSizeLength
            ebml_str(&[0x42, 0x82], "webm"),
            ebml_uint(&[0x42, 0x87], 2), // DocTypeVersion
            ebml_uint(&[0x42, 0x85], 2), // DocTypeReadVersion
        ]),
    );

    let duration_ms = frames
        .iter()
        .map(|frame| frame.timestamp_us / 1000.0 + frame_ms)
        .fold(0.0f64, f64::max)
        .max(frame_ms);
    let info = ebml_elem(
        &[0x15, 0x49, 0xA9, 0x66],
        &ebml_join(&[
            ebml_uint(&[0x2A, 0xD7, 0xB1], 1_000_000), // TimecodeScale: 1 ms
            ebml_str(&[0x4D, 0x80], "ASCII Studio"),   // MuxingApp
            ebml_str(&[0x57, 0x41], "ASCII Studio"),   // WritingApp
            ebml_float(&[0x44, 0x89], duration_ms),    // Duration
        ]),
    );
    let track = ebml_elem(
        &[0xAE],
        &ebml_join(&[
            ebml_uint(&[0xD7], 1),       // TrackNumber
            ebml_uint(&[0x73, 0xC5], 1), // TrackUID
            ebml_uint(&[0x83], 1),       // TrackType: video
            ebml_uint(&[0x9C], 0),       // FlagLacing
            ebml_str(&[0x86], "V_VP8"),  // CodecID
            ebml_elem(
                &[0xE0],
                &ebml_join(&[
                    ebml_uint(&[0xB0], width as u64),  // PixelWidth
                    ebml_uint(&[0xBA], height as u64), // PixelHeight
                ]),
            ),
        ]),
    );
    let tracks = ebml_elem(&[0x16, 0x54, 0xAE, 0x6B], &track);

    // Un cluster nuevo por keyframe (o si el tiempo relativo ya no cabe en i16).
    let mut clusters: Vec<Vec<u8>> = Vec::new();
    let mut cue_times: Vec<i64> = Vec::new();
    let mut current: Option<(i64, Vec<Vec<u8>>)> = None;
    for frame in frames {
        let ts_ms = (frame.timestamp_us / 1000.0).round() as i64;
        let start_new = match &current {
            None => true,
            Some((start_ms, _)) => {
                frame.keyframe || ts_ms - *start_ms > 30_000 || ts_ms - *start_ms < -32_768
            }
        };
        if start_new {
            if let Some((start_ms, blocks)) = current.take() {
                let mut body = ebml_uint(&[0xE7], start_ms.max(0) as u64);
                for block in blocks {
                    body.extend_from_slice(&block);
                }
                clusters.push(ebml_elem(&[0x1F, 0x43, 0xB6, 0x75], &body));
            }
            cue_times.push(ts_ms.max(0));
            current = Some((ts_ms, Vec::new()));
        }
        let Some((start_ms, blocks)) = current.as_mut() else {
            continue;
        };
        let relative = (ts_ms - *start_ms).clamp(i16::MIN as i64, i16::MAX as i64) as i16;
        let mut block = Vec::with_capacity(4 + frame.data.len());
        block.push(0x81); // pista 1 en VINT
        block.extend_from_slice(&relative.to_be_bytes());
        block.push(if frame.keyframe { 0x80 } else { 0x00 });
        block.extend_from_slice(&frame.data);
        blocks.push(ebml_elem(&[0xA3], &block));
    }
    if let Some((start_ms, blocks)) = current.take() {
        let mut body = ebml_uint(&[0xE7], start_ms.max(0) as u64);
        for block in blocks {
            body.extend_from_slice(&block);
        }
        clusters.push(ebml_elem(&[0x1F, 0x43, 0xB6, 0x75], &body));
    }

    let mut offset = info.len() + tracks.len();
    let mut cue_points = Vec::with_capacity(clusters.len());
    for (cluster, cue_time) in clusters.iter().zip(cue_times.iter()) {
        let cue = ebml_elem(
            &[0xBB],
            &ebml_join(&[
                ebml_uint(&[0xB3], (*cue_time).max(0) as u64),
                ebml_elem(
                    &[0xB7],
                    &ebml_join(&[ebml_uint(&[0xF7], 1), ebml_uint(&[0xF1], offset as u64)]),
                ),
            ]),
        );
        cue_points.push(cue);
        offset += cluster.len();
    }
    let cues = ebml_elem(&[0x1C, 0x53, 0xBB, 0x6B], &ebml_join(&cue_points));

    let mut segment_body = Vec::with_capacity(offset + cues.len());
    segment_body.extend_from_slice(&info);
    segment_body.extend_from_slice(&tracks);
    for cluster in &clusters {
        segment_body.extend_from_slice(cluster);
    }
    segment_body.extend_from_slice(&cues);
    let segment = ebml_elem(&[0x18, 0x53, 0x80, 0x67], &segment_body);

    let mut out = ebml;
    out.extend_from_slice(&segment);
    out
}

/// Codifica una secuencia de celdas a WebM con WebCodecs (VP8) y la descarga,
/// sin ffmpeg ni grabación en tiempo real. `MediaRecorder` no entrega datos en
/// WebView2, por eso se codifica fotograma a fotograma y se empaqueta el WebM.
fn record_frames_webm(
    frames: Vec<Vec<Cell>>,
    cols: usize,
    rows: usize,
    fps: f64,
    bg: Rgb,
    name: String,
    cb: impl FnOnce(Result<String, String>) + 'static,
) {
    let fps = fps.max(1.0);
    if frames.is_empty() {
        cb(Err("No hay fotogramas que grabar".into()));
        return;
    }
    let base_w = cols * engine::GW;
    let scale = (640usize / base_w.max(1)).clamp(1, 3) as u32;
    let Some(canvas) = crate::render::anim_canvas(cols, rows, scale) else {
        cb(Err("No se pudo crear el canvas".into()));
        return;
    };

    let frames_out: Rc<RefCell<Vec<EncodedFrame>>> = Rc::new(RefCell::new(Vec::new()));
    let last_error: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let output_slot = frames_out.clone();
    let on_output = Closure::<dyn FnMut(JsValue)>::new(move |chunk: JsValue| {
        let keyframe =
            js_get(&chunk, "type").is_some_and(|v| v.as_string().as_deref() == Some("key"));
        let timestamp_us = js_get(&chunk, "timestamp")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let len = js_get(&chunk, "byteLength")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as u32;
        if len == 0 {
            return;
        }
        let Some(copy_to) =
            js_get(&chunk, "copyTo").and_then(|v| v.dyn_into::<js_sys::Function>().ok())
        else {
            return;
        };
        let array = js_sys::Uint8Array::new_with_length(len);
        if copy_to.call1(&chunk, &array).is_err() {
            return;
        }
        let mut data = vec![0u8; len as usize];
        array.copy_to(&mut data);
        output_slot.borrow_mut().push(EncodedFrame {
            data,
            keyframe,
            timestamp_us,
        });
    });

    let error_slot = last_error.clone();
    let on_error = Closure::<dyn FnMut(JsValue)>::new(move |err: JsValue| {
        *error_slot.borrow_mut() = Some(js_error_text(&err, "Error del codificador de vídeo"));
    });

    let init = js_sys::Object::new();
    js_set(
        &init,
        "output",
        on_output.as_ref().unchecked_ref::<JsValue>(),
    );
    js_set(&init, "error", on_error.as_ref().unchecked_ref::<JsValue>());
    let encoder = match JsVideoEncoder::new_encoder(&init) {
        Ok(encoder) => encoder,
        Err(err) => {
            cb(Err(format!(
                "WebCodecs no está disponible en esta versión de WebView2: {}",
                js_error_text(&err, "sin VideoEncoder")
            )));
            return;
        }
    };

    wasm_bindgen_futures::spawn_local(async move {
        let result: Result<String, String> = async {
            let width = canvas.width();
            let height = canvas.height();
            let config = js_sys::Object::new();
            js_set(&config, "codec", &JsValue::from_str("vp8"));
            js_set(&config, "width", &JsValue::from_f64(width as f64));
            js_set(&config, "height", &JsValue::from_f64(height as f64));
            let bitrate = (width as f64 * height as f64 * fps * 0.10).clamp(350_000.0, 6_000_000.0);
            js_set(&config, "bitrate", &JsValue::from_f64(bitrate));
            js_set(&config, "framerate", &JsValue::from_f64(fps));
            js_set(&config, "latencyMode", &JsValue::from_str("quality"));
            encoder.configure(&config).map_err(|err| {
                js_error_text(&err, "WebView2 no pudo configurar el codificador VP8")
            })?;

            let frame_dur_us = (1_000_000.0 / fps).round().max(1.0);
            let key_interval = ((fps * 2.0).round() as usize).max(1);
            for (index, cells) in frames.iter().enumerate() {
                if let Some(err) = last_error.borrow().clone() {
                    return Err(err);
                }
                if !crate::render::draw_cells_canvas(&canvas, cells, cols, rows, bg, scale) {
                    return Err("No se pudo dibujar un fotograma".into());
                }
                let frame_init = js_sys::Object::new();
                js_set(
                    &frame_init,
                    "timestamp",
                    &JsValue::from_f64(index as f64 * frame_dur_us),
                );
                js_set(&frame_init, "duration", &JsValue::from_f64(frame_dur_us));
                let frame = JsVideoFrame::new_frame(&canvas, &frame_init)
                    .map_err(|err| js_error_text(&err, "No se pudo capturar el fotograma"))?;
                let options = js_sys::Object::new();
                if index % key_interval == 0 {
                    js_set(&options, "keyFrame", &JsValue::TRUE);
                }
                let encoded = encoder.encode_frame(&frame, &options);
                frame.close_frame();
                encoded.map_err(|err| js_error_text(&err, "No se pudo codificar el fotograma"))?;

                // Contrapresión: si la cola del codificador crece, esperamos.
                loop {
                    if last_error.borrow().is_some() {
                        break;
                    }
                    if encoder.encode_queue_size() < 6 {
                        break;
                    }
                    gloo_timers::future::TimeoutFuture::new(4).await;
                }
            }
            let _ = wasm_bindgen_futures::JsFuture::from(encoder.flush()).await;
            encoder.close_encoder();
            if let Some(err) = last_error.borrow().clone() {
                return Err(err);
            }
            let mut out_frames = frames_out.borrow().clone();
            if out_frames.is_empty() {
                return Err("El codificador no produjo ningún fotograma de vídeo".into());
            }
            out_frames.sort_by(|a, b| {
                a.timestamp_us
                    .partial_cmp(&b.timestamp_us)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let bytes = mux_webm(&out_frames, width, height, frame_dur_us / 1000.0);
            let file = format!("{}.webm", safe_name(&name));
            download_bytes(&file, "video/webm", &bytes);
            Ok(file)
        }
        .await;
        cb(result);
        drop(on_output);
        drop(on_error);
    });
}
/// Graba la animación a WebM (VP8 con WebCodecs), sin ffmpeg.
pub fn export_anim_webm(ed: &Editor, cb: impl FnOnce(Result<String, String>) + 'static) {
    let Some(anim) = ed.anim.as_ref() else {
        cb(Err("No hay proyecto de animación".into()));
        return;
    };
    if anim.objects.is_empty() {
        cb(Err("Añade al menos un objeto a la animación".into()));
        return;
    }
    let total = anim.len();
    if total > 600 {
        cb(Err("Máximo 600 fotogramas por grabación".into()));
        return;
    }
    let frames: Vec<Vec<Cell>> = (0..total).map(|f| anim.compose(f)).collect();
    record_frames_webm(
        frames,
        anim.cols,
        anim.rows,
        anim.fps.max(1.0),
        anim.bg,
        anim.name.clone(),
        cb,
    );
}

/// Graba directamente a WebM la composición completa del timeline de vídeo
/// (todos los clips, pistas, máscaras, efectos y fondos), sin ffmpeg.
pub fn export_video_webm(ed: &Editor, cb: impl FnOnce(Result<String, String>) + 'static) {
    let Some(clip) = ed.video.as_ref() else {
        cb(Err("No hay vídeo cargado".into()));
        return;
    };
    let total = ed.video_len();
    if total == 0 {
        cb(Err("El vídeo no tiene fotogramas".into()));
        return;
    }
    if total > 1200 {
        cb(Err("Máximo 1200 fotogramas por grabación".into()));
        return;
    }
    let frames: Vec<Vec<Cell>> = (0..total)
        .filter_map(|index| ed.video_cells_at(index).map(|(cells, _, _)| cells))
        .collect();
    if frames.len() != total {
        cb(Err(
            "No se pudieron componer los fotogramas del timeline".into()
        ));
        return;
    }
    record_frames_webm(
        frames,
        clip.cols,
        clip.rows,
        clip.fps.max(1.0),
        ed.import.bg,
        clip.name.clone(),
        cb,
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_cleans_dangerous_names() {
        assert_eq!(safe_name("- Faith video!.mp4"), "Faith video__mp4");
        assert_eq!(safe_name("  ---  "), "ascii-studio");
        assert_eq!(safe_name(""), "ascii-studio");
        assert_eq!(safe_name("foto.png"), "foto_png");
    }

    #[test]
    fn mux_webm_writes_ebml_and_webm_doctype() {
        let frames = vec![
            EncodedFrame {
                data: vec![1, 2, 3, 4],
                keyframe: true,
                timestamp_us: 0.0,
            },
            EncodedFrame {
                data: vec![5, 6, 7, 8],
                keyframe: false,
                timestamp_us: 200_000.0,
            },
        ];
        let bytes = mux_webm(&frames, 320, 180, 200.0);
        assert_eq!(&bytes[..4], &[0x1A, 0x45, 0xDF, 0xA3]);
        assert!(bytes.windows(4).any(|w| w == b"webm"));
        assert!(bytes.windows(12).any(|w| w == b"ASCII Studio"));
        assert!(bytes.windows(4).any(|w| w == [0x1F, 0x43, 0xB6, 0x75])); // Cluster
        assert!(bytes.windows(4).any(|w| w == [0x1C, 0x53, 0xBB, 0x6B])); // Cues
        assert!(bytes.len() > 100);
    }

    #[test]
    fn mux_webm_without_frames_is_still_valid_header() {
        let bytes = mux_webm(&[], 64, 32, 100.0);
        assert_eq!(&bytes[..4], &[0x1A, 0x45, 0xDF, 0xA3]);
        assert!(bytes.windows(4).any(|w| w == b"webm"));
    }
}
