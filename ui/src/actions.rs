//! Comandos de menú, atajos y acciones del editor.

use wasm_bindgen::JsCast;

use crate::editor::{Ctx, DragKind, Modal, PanelTab, SelectMode};
use crate::engine::PALETTES;
use crate::io;
use crate::model::Blend;

use gloo_timers::future::TimeoutFuture;
use wasm_bindgen_futures::spawn_local;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewDoc,
    OpenImage,
    OpenProject,
    SaveProject,
    ExportPng,
    ExportTxt,
    ExportHtml,
    ExportSvg,
    ExportAnsi,
    OpenVideo,
    VideoPlayPause,
    VideoStop,
    VideoExportGif,
    VideoExportWebm,
    AnimStart,
    AnimDemo,
    AnimPlayPause,
    AnimStop,
    AnimExit,
    AnimExportGif,
    AnimExportWebm,
    AnimAsset(usize),
    AnimFromSelection,
    AnimFromDocument,
    AnimDeleteObject,
    AnimDuplicateObject,
    AnimRemoveKey,
    FrameStep(i32),
    FrameEdge(bool),
    ToggleOnion,
    Nudge(i32, i32),
    ImportSettings,
    Reconvert,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    CopyAscii,
    Delete,
    SelectAll,
    Deselect,
    InvertSelection,
    FeatherSelection,
    SmoothSelection,
    RemoveBackground,
    SelectBackground,
    AutoLevels,
    Grayscale,
    InvertColors,
    NewLayer,
    DuplicateLayer,
    DeleteLayer,
    MergeDown,
    Flatten,
    LayerUp,
    LayerDown,
    ToggleGrid,
    ToggleRulers,
    ToggleChecker,
    Fit,
    ZoomIn,
    ZoomOut,
    Zoom100,
    ResizeCanvas,
    About,
    Shortcuts,
    CloseModal,
    FocusCanvas,
}

pub fn exec(ctx: &Ctx, cmd: Command) {
    match cmd {
        Command::NewDoc => ctx.with(|ed| ed.modal = Modal::NewDoc),
        Command::OpenImage => open_media(ctx, "image"),
        Command::OpenVideo => open_media(ctx, "video"),
        Command::VideoPlayPause => {
            let (has, playing) = ctx.read(|ed| (ed.video.is_some(), ed.video_playing));
            if !has {
                ctx.with(|ed| ed.status = "Abre un vídeo para reproducirlo".into());
                return;
            }
            if playing {
                ctx.with(|ed| {
                    ed.pause_video();
                    ed.status = "Vídeo en pausa".into();
                });
            } else {
                let token = ctx.with(|ed| {
                    if ed.video_frame + 1 >= ed.video_len() {
                        ed.apply_video_frame(0);
                    }
                    ed.video_playing = true;
                    ed.video_play_token = ed.video_play_token.wrapping_add(1);
                    ed.status = "Reproduciendo vídeo".into();
                    ed.video_play_token
                });
                start_video_playback(ctx.clone(), token);
            }
        }
        Command::VideoStop => {
            ctx.with(|ed| {
                ed.pause_video();
                if ed.video.is_some() {
                    ed.apply_video_frame(0);
                }
                ed.status = "Vídeo detenido".into();
            });
        }
        Command::VideoExportGif => {
            if ctx.read(|ed| ed.video.is_none()) {
                ctx.with(|ed| ed.status = "Abre un vídeo para exportar GIF".into());
                return;
            }
            ctx.with(|ed| {
                ed.pause_video();
                ed.status = "Generando GIF animado…".into();
            });
            let ctx_progress = ctx.clone();
            let ctx_done = ctx.clone();
            io::export_gif_async(
                ctx.ed.clone(),
                move |done, total| {
                    ctx_progress.with(|ed| {
                        ed.status = format!("Generando GIF… {done}/{total}");
                    });
                },
                move |result| {
                    ctx_done.with(|ed| match result {
                        Ok(name) => ed.status = format!("GIF exportado: {name}"),
                        Err(e) => ed.status = format!("GIF: {e}"),
                    });
                },
            );
        }
        Command::VideoExportWebm => {
            if ctx.read(|ed| ed.video.is_none()) {
                ctx.with(|ed| ed.status = "Abre un vídeo para exportar WebM".into());
                return;
            }
            ctx.with(|ed| {
                ed.pause_video();
                ed.status = "Grabando vídeo WebM…".into();
            });
            let ctx2 = ctx.clone();
            let cb_ctx = ctx.clone();
            {
                let ed = ctx2.ed.borrow();
                io::export_video_webm(&ed, move |result| {
                    cb_ctx.with(|ed| match result {
                        Ok(name) => ed.status = format!("Vídeo WebM exportado: {name}"),
                        Err(e) => ed.status = format!("WebM: {e}"),
                    });
                });
            }
        }
        Command::AnimStart => {
            ctx.ed.borrow_mut().anim_start();
            ctx.fit();
        }
        Command::AnimDemo => {
            ctx.ed.borrow_mut().anim_demo();
            ctx.fit();
        }
        Command::AnimPlayPause => {
            let (exists, playing) = ctx.read(|ed| (ed.anim.is_some(), ed.anim_playing));
            if !exists {
                ctx.with(|ed| ed.status = "Pulsa «Nuevo proyecto» para empezar".into());
                return;
            }
            if playing {
                ctx.with(|ed| {
                    ed.pause_anim();
                    ed.status = "Animación en pausa".into();
                });
            } else {
                let token = ctx.with(|ed| {
                    if ed.anim_frame + 1 >= ed.anim_len() {
                        ed.apply_anim_frame(0);
                    }
                    ed.anim_playing = true;
                    ed.anim_play_token = ed.anim_play_token.wrapping_add(1);
                    ed.status = "Reproduciendo animación".into();
                    ed.anim_play_token
                });
                start_anim_playback(ctx.clone(), token);
            }
        }
        Command::AnimStop => {
            ctx.with(|ed| {
                ed.pause_anim();
                if ed.anim.is_some() {
                    ed.apply_anim_frame(0);
                }
                ed.status = "Animación detenida".into();
            });
        }
        Command::AnimExit => {
            ctx.ed.borrow_mut().anim_exit();
            ctx.fit();
        }
        Command::AnimExportGif => {
            if ctx.read(|ed| ed.anim.is_none()) {
                ctx.with(|ed| ed.status = "Crea un proyecto de animación primero".into());
                return;
            }
            ctx.with(|ed| {
                ed.pause_anim();
                ed.status = "Generando GIF animado…".into();
            });
            let ctx_progress = ctx.clone();
            let ctx_done = ctx.clone();
            io::export_anim_gif_async(
                ctx.ed.clone(),
                move |done, total| {
                    ctx_progress.with(|ed| {
                        ed.status = format!("Generando GIF… {done}/{total}");
                    });
                },
                move |result| {
                    ctx_done.with(|ed| match result {
                        Ok(name) => ed.status = format!("GIF exportado: {name}"),
                        Err(e) => ed.status = format!("GIF: {e}"),
                    });
                },
            );
        }
        Command::AnimExportWebm => {
            if ctx.read(|ed| ed.anim.is_none()) {
                ctx.with(|ed| ed.status = "Crea un proyecto de animación primero".into());
                return;
            }
            ctx.with(|ed| {
                ed.pause_anim();
                ed.status = "Grabando WebM…".into();
            });
            let ctx2 = ctx.clone();
            let cb_ctx = ctx.clone();
            {
                let ed = ctx2.ed.borrow();
                io::export_anim_webm(&ed, move |result| {
                    cb_ctx.with(|ed| match result {
                        Ok(name) => ed.status = format!("WebM exportado: {name}"),
                        Err(e) => ed.status = format!("WebM: {e}"),
                    });
                });
            }
        }
        Command::AnimAsset(index) => {
            let result = ctx.ed.borrow_mut().anim_add_asset(index);
            if let Err(e) = result {
                ctx.with(|ed| ed.status = e);
            }
            ctx.fit();
        }
        Command::AnimFromSelection => {
            let result = ctx.ed.borrow_mut().anim_object_from_selection();
            ctx.with(|ed| match result {
                Ok(()) => ed.status = "Objeto creado desde la selección".into(),
                Err(e) => ed.status = e,
            });
            ctx.fit();
        }
        Command::AnimFromDocument => {
            let result = ctx.ed.borrow_mut().anim_object_from_document();
            ctx.with(|ed| match result {
                Ok(()) => ed.status = "Imagen actual convertida en objeto".into(),
                Err(e) => ed.status = e,
            });
            ctx.fit();
        }
        Command::AnimDeleteObject => {
            if let Some(index) = ctx.read(|ed| ed.anim_sel_obj) {
                ctx.ed.borrow_mut().anim_delete_object(index);
            }
        }
        Command::AnimDuplicateObject => {
            if let Some(index) = ctx.read(|ed| ed.anim_sel_obj) {
                ctx.ed.borrow_mut().anim_duplicate_object(index);
            }
        }
        Command::AnimRemoveKey => {
            if let Some(index) = ctx.read(|ed| ed.anim_sel_obj) {
                let removed = ctx.ed.borrow_mut().anim_remove_key(index);
                ctx.with(|ed| {
                    ed.status = if removed {
                        "Keyframe eliminado".into()
                    } else {
                        "No hay keyframe en este fotograma".into()
                    };
                });
            }
        }
        Command::FrameStep(delta) => {
            ctx.with(|ed| {
                if ed.anim.is_some() {
                    ed.pause_anim();
                    let len = ed.anim_len();
                    let next = (ed.anim_frame as i32 + delta).clamp(0, len.saturating_sub(1) as i32)
                        as usize;
                    ed.apply_anim_frame(next);
                    ed.status = format!("Fotograma {} / {}", next + 1, len.max(1));
                } else if ed.video.is_some() {
                    ed.pause_video();
                    let len = ed.video_len();
                    let next = (ed.video_frame as i32 + delta)
                        .clamp(0, len.saturating_sub(1) as i32)
                        as usize;
                    ed.apply_video_frame(next);
                    ed.status = format!("Fotograma {} / {}", next + 1, len.max(1));
                }
            });
        }
        Command::FrameEdge(start) => {
            ctx.with(|ed| {
                if ed.anim.is_some() {
                    ed.pause_anim();
                    let len = ed.anim_len();
                    let frame = if start { 0 } else { len.saturating_sub(1) };
                    ed.apply_anim_frame(frame);
                    ed.status = format!("Fotograma {} / {}", frame + 1, len.max(1));
                } else if ed.video.is_some() {
                    ed.pause_video();
                    let len = ed.video_len();
                    let frame = if start { 0 } else { len.saturating_sub(1) };
                    ed.apply_video_frame(frame);
                    ed.status = format!("Fotograma {} / {}", frame + 1, len.max(1));
                }
            });
        }
        Command::ToggleOnion => {
            ctx.with(|ed| {
                ed.view.onion = !ed.view.onion;
                ed.status = format!(
                    "Onion skin {}",
                    if ed.view.onion {
                        "activado"
                    } else {
                        "desactivado"
                    }
                );
            });
        }
        Command::Nudge(dx, dy) => {
            ctx.ed.borrow_mut().nudge(dx, dy);
        }
        Command::OpenProject => open_media(ctx, "project"),
        Command::SaveProject => {
            io::save_project(&ctx.ed.borrow());
            ctx.ed.borrow_mut().mark_saved();
            io::set_native_dirty(false);
            ctx.with(|ed| ed.status = "Proyecto guardado (.ascs.json)".into());
        }
        Command::ExportPng => {
            let (scale, transparent) = ctx.read(|ed| (ed.export_scale, ed.export_transparent));
            let ed_ptr = ctx.ed.borrow();
            io::export_png(&ed_ptr, scale, transparent, |res| {
                if let Err(e) = res {
                    web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&e));
                }
            });
            drop(ed_ptr);
            ctx.with(|ed| ed.status = format!("PNG exportado a {scale}x"));
        }
        Command::ExportTxt => {
            io::export_txt(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "TXT exportado".into());
        }
        Command::ExportHtml => {
            let (file, html) = io::html_export(&ctx.ed.borrow());
            io::download_text(&file, "text/html", &html);
            ctx.with(|ed| {
                ed.html_preview = html;
                ed.modal = Modal::HtmlCode;
                ed.status = format!("HTML exportado: {file}");
            });
        }
        Command::ExportSvg => {
            io::export_svg(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "SVG exportado".into());
        }
        Command::ExportAnsi => {
            io::export_ansi(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "ANSI exportado".into());
        }
        Command::ImportSettings => {
            ctx.with(|ed| {
                if ed.source.is_some() {
                    ed.modal = Modal::Import;
                } else {
                    ed.status = "Carga una imagen para ajustar la conversión".into();
                }
            });
        }
        Command::Reconvert => {
            let r = ctx.ed.borrow_mut().reconvert();
            ctx.with(|ed| {
                if let Err(e) = r {
                    ed.status = e;
                }
            });
            ctx.fit();
        }
        Command::Undo => {
            ctx.ed.borrow_mut().undo();
            ctx.bump();
        }
        Command::Redo => {
            ctx.ed.borrow_mut().redo();
            ctx.bump();
        }
        Command::Cut => {
            ctx.ed.borrow_mut().copy_selection(true);
            ctx.bump();
        }
        Command::Copy => {
            ctx.ed.borrow_mut().copy_selection(false);
            ctx.bump();
        }
        Command::Paste => {
            ctx.ed.borrow_mut().paste();
            ctx.bump();
        }
        Command::CopyAscii => {
            io::copy_ascii(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "ASCII copiado al portapapeles".into());
        }
        Command::Delete => {
            ctx.ed.borrow_mut().delete_selection();
            ctx.bump();
        }
        Command::SelectAll => {
            ctx.ed.borrow_mut().select_all();
            ctx.bump();
        }
        Command::Deselect => {
            ctx.ed.borrow_mut().deselect();
            ctx.bump();
        }
        Command::InvertSelection => {
            ctx.ed.borrow_mut().selection.invert();
            ctx.with(|ed| ed.status = "Selección invertida".into());
        }
        Command::FeatherSelection => {
            ctx.with(|ed| {
                let (w, h) = (ed.doc.width, ed.doc.height);
                let f = ed.opts.feather.max(1);
                ed.selection.feather(w, h, f as usize);
                ed.status = format!("Selección suavizada ({f})");
            });
        }
        Command::SmoothSelection => {
            ctx.with(|ed| {
                let (w, h) = (ed.doc.width, ed.doc.height);
                ed.selection.smooth(w, h, 1);
                ed.status = "Selección cerrada".into();
            });
        }
        Command::RemoveBackground => {
            ctx.ed.borrow_mut().remove_background();
            ctx.bump();
        }
        Command::SelectBackground => {
            ctx.ed.borrow_mut().select_background();
            ctx.bump();
        }
        Command::AutoLevels => {
            ctx.ed.borrow_mut().auto_levels();
            ctx.bump();
        }
        Command::Grayscale => {
            ctx.ed.borrow_mut().grayscale();
            ctx.bump();
        }
        Command::InvertColors => {
            ctx.ed.borrow_mut().invert_colors();
            ctx.bump();
        }
        Command::NewLayer => {
            ctx.with(|ed| {
                ed.record("Nueva capa");
                let n = ed.doc.layers.len() + 1;
                ed.doc.add_layer(&format!("Capa {n}"));
                ed.panel = PanelTab::Layers;
                ed.status = "Capa nueva".into();
            });
        }
        Command::DuplicateLayer => {
            ctx.with(|ed| {
                ed.record("Duplicar capa");
                let idx = ed.doc.active;
                ed.doc.duplicate_layer(idx);
                ed.status = "Capa duplicada".into();
            });
        }
        Command::DeleteLayer => {
            ctx.with(|ed| {
                if ed.doc.layers.len() <= 1 {
                    ed.status = "No se puede borrar la única capa".into();
                    return;
                }
                ed.record("Borrar capa");
                let idx = ed.doc.active;
                ed.doc.remove_layer(idx);
                ed.status = "Capa eliminada".into();
            });
        }
        Command::MergeDown => {
            ctx.with(|ed| {
                ed.record("Fusionar hacia abajo");
                let idx = ed.doc.active;
                if ed.doc.merge_down(idx) {
                    ed.status = "Capas fusionadas".into();
                } else {
                    ed.status = "No hay capa debajo".into();
                }
            });
        }
        Command::Flatten => {
            ctx.with(|ed| {
                ed.record("Aplanar imagen");
                ed.doc.flatten();
                ed.status = "Imagen aplanada".into();
            });
        }
        Command::LayerUp => {
            ctx.with(|ed| {
                let i = ed.doc.active;
                if i + 1 < ed.doc.layers.len() {
                    ed.record("Subir capa");
                    ed.doc.layers.swap(i, i + 1);
                    ed.doc.active = i + 1;
                    ed.status = "Capa subida".into();
                } else {
                    ed.status = "La capa ya está arriba".into();
                }
            });
        }
        Command::LayerDown => {
            ctx.with(|ed| {
                let i = ed.doc.active;
                if i > 0 {
                    ed.record("Bajar capa");
                    ed.doc.layers.swap(i, i - 1);
                    ed.doc.active = i - 1;
                    ed.status = "Capa bajada".into();
                } else {
                    ed.status = "La capa ya está abajo".into();
                }
            });
        }
        Command::ToggleGrid => {
            ctx.with(|ed| {
                ed.view.show_grid = !ed.view.show_grid;
                ed.status = format!(
                    "Rejilla {}",
                    if ed.view.show_grid {
                        "activada"
                    } else {
                        "desactivada"
                    }
                );
            });
        }
        Command::ToggleRulers => {
            ctx.with(|ed| {
                ed.view.show_rulers = !ed.view.show_rulers;
                ed.status = format!(
                    "Reglas {}",
                    if ed.view.show_rulers {
                        "activadas"
                    } else {
                        "desactivadas"
                    }
                );
            });
        }
        Command::ToggleChecker => {
            ctx.with(|ed| {
                ed.view.checker = !ed.view.checker;
                ed.status = format!(
                    "Damero {}",
                    if ed.view.checker {
                        "activado"
                    } else {
                        "desactivado"
                    }
                );
            });
        }
        Command::Fit => ctx.fit(),
        Command::ZoomIn => {
            let (w, h) = ctx.canvas_size();
            ctx.with(|ed| ed.zoom_at(1.25, w / 2.0, h / 2.0));
        }
        Command::ZoomOut => {
            let (w, h) = ctx.canvas_size();
            ctx.with(|ed| ed.zoom_at(0.8, w / 2.0, h / 2.0));
        }
        Command::Zoom100 => {
            let (w, h) = ctx.canvas_size();
            ctx.with(|ed| {
                ed.view.zoom = 1.0;
                ed.center_view(w, h);
            });
        }
        Command::ResizeCanvas => ctx.with(|ed| ed.modal = Modal::CanvasSize),
        Command::About => ctx.with(|ed| ed.modal = Modal::About),
        Command::Shortcuts => ctx.with(|ed| ed.modal = Modal::Shortcuts),
        Command::CloseModal => ctx.with(|ed| ed.modal = Modal::None),
        Command::FocusCanvas => {
            if let Some(el) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("workspace-canvas"))
            {
                if let Some(el) = el.dyn_ref::<web_sys::HtmlElement>() {
                    let _ = el.focus();
                }
            }
        }
    }
    ctx.bump();
}

fn start_video_playback(ctx: Ctx, token: u64) {
    spawn_local(async move {
        loop {
            let (playing, still, fps, speed) = ctx.read(|ed| {
                (
                    ed.video_playing,
                    ed.video_play_token == token,
                    ed.video.as_ref().map(|v| v.fps).unwrap_or(10.0),
                    ed.video_speed.max(0.1) as f64,
                )
            });
            if !playing || !still {
                break;
            }
            let delay = (1000.0 / (fps * speed)).round().clamp(16.0, 4000.0) as u32;
            TimeoutFuture::new(delay).await;

            let mut finished = false;
            ctx.with(|ed| {
                if !ed.video_playing || ed.video_play_token != token {
                    return;
                }
                let len = ed.video_len();
                if len == 0 {
                    ed.video_playing = false;
                    return;
                }
                let next = ed.video_frame + 1;
                if next < len {
                    ed.apply_video_frame(next);
                } else if ed.video_loop {
                    ed.apply_video_frame(0);
                } else {
                    ed.video_playing = false;
                    finished = true;
                }
            });
            if finished {
                break;
            }
        }
    });
}

fn start_anim_playback(ctx: Ctx, token: u64) {
    spawn_local(async move {
        loop {
            let (playing, still, fps, speed) = ctx.read(|ed| {
                (
                    ed.anim_playing,
                    ed.anim_play_token == token,
                    ed.anim.as_ref().map(|a| a.fps).unwrap_or(10.0),
                    ed.anim_speed.max(0.1) as f64,
                )
            });
            if !playing || !still {
                break;
            }
            let delay = (1000.0 / (fps.max(1.0) * speed))
                .round()
                .clamp(16.0, 4000.0) as u32;
            TimeoutFuture::new(delay).await;

            let mut finished = false;
            ctx.with(|ed| {
                if !ed.anim_playing || ed.anim_play_token != token {
                    return;
                }
                let len = ed.anim_len();
                if len == 0 {
                    ed.anim_playing = false;
                    return;
                }
                let next = ed.anim_frame + 1;
                if next < len {
                    ed.apply_anim_frame(next);
                } else if ed.anim_loop {
                    ed.apply_anim_frame(0);
                } else {
                    ed.anim_playing = false;
                    finished = true;
                }
            });
            if finished {
                break;
            }
        }
    });
}

/// Abre archivos con el selector del WebView (input oculto). Es más fiable que
/// el diálogo nativo dentro de WebView2 y funciona igual en el navegador.
fn open_media(_ctx: &Ctx, kind: &str) {
    click_input(match kind {
        "video" => "file-video",
        "project" => "file-project",
        _ => "file-image",
    });
}

/// Abre directamente el selector de archivo del WebView (input oculto), sin
/// pasar por el diálogo nativo. Es el camino más fiable para los accesos
/// rápidos de la bienvenida.
pub fn pick_quick(kind: &str) {
    click_input(match kind {
        "video" => "file-video",
        "project" => "file-project",
        _ => "file-image",
    });
}

fn click_input(id: &'static str) {
    // Diferido al siguiente tick: pulsar el input dentro del propio listener de
    // clic de Leptos reentraba en la closure delegada («closure invoked
    // recursively or after being dropped») y el botón quedaba inerte.
    leptos::set_timeout(
        move || {
            if let Some(input) = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.get_element_by_id(id))
                .and_then(|element| element.dyn_into::<web_sys::HtmlInputElement>().ok())
            {
                input.click();
            }
        },
        std::time::Duration::from_millis(0),
    );
}

pub fn apply_tool_shortcut(ctx: &Ctx, key: &str) -> bool {
    let tool = match key.to_ascii_lowercase().as_str() {
        "v" => crate::tools::Tool::Move,
        "b" => crate::tools::Tool::Pencil,
        "e" => crate::tools::Tool::Eraser,
        "g" => crate::tools::Tool::Fill,
        "r" => crate::tools::Tool::Gradient,
        "t" => crate::tools::Tool::Text,
        "u" => crate::tools::Tool::Shape,
        "m" => crate::tools::Tool::RectSelect,
        "l" => crate::tools::Tool::Lasso,
        "w" => crate::tools::Tool::Wand,
        "o" => crate::tools::Tool::Object,
        "i" => crate::tools::Tool::Eyedropper,
        "h" => crate::tools::Tool::Hand,
        "z" => crate::tools::Tool::Zoom,
        _ => return false,
    };
    ctx.with(|ed| {
        ed.tool = tool;
        ed.status = format!("{} ({})", tool.label(), tool.shortcut());
    });
    true
}

pub fn cycle_palette(ctx: &Ctx, delta: i32) {
    ctx.with(|ed| {
        let n = PALETTES.len() as i32;
        let next = (ed.import.palette as i32 + delta).rem_euclid(n) as usize;
        ed.import.palette = next;
        ed.status = format!("Paleta: {}", PALETTES[next].name);
    });
}

pub fn set_select_mode(ctx: &Ctx, mode: SelectMode) {
    ctx.with(|ed| ed.opts.select_mode = mode);
}

pub fn set_blend(ctx: &Ctx, blend: Blend) {
    ctx.with(|ed| {
        if let Some(layer) = ed.doc.active_layer_mut() {
            layer.blend = blend;
        }
    });
}

pub fn set_layer_visibility(ctx: &Ctx, index: usize, visible: bool) {
    ctx.with(|ed| {
        if let Some(layer) = ed.doc.layers.get_mut(index) {
            layer.visible = visible;
        }
        ed.status = if visible {
            "Capa visible".into()
        } else {
            "Capa oculta".into()
        };
    });
}

pub fn set_layer_locked(ctx: &Ctx, index: usize, locked: bool) {
    ctx.with(|ed| {
        if let Some(layer) = ed.doc.layers.get_mut(index) {
            layer.locked = locked;
        }
        ed.status = if locked {
            "Capa bloqueada".into()
        } else {
            "Capa desbloqueada".into()
        };
    });
}

pub fn toggle_modal(ctx: &Ctx, modal: Modal) {
    ctx.with(|ed| {
        ed.modal = if ed.modal == modal {
            Modal::None
        } else {
            modal
        };
    });
}

pub fn cancel_drag(ctx: &Ctx) {
    ctx.with(|ed| {
        if let Some(drag) = ed.drag.take() {
            if drag.kind == DragKind::Move {
                if let Some(snapshot) = drag.layer_snapshot {
                    if let Some(layer) = ed.doc.active_layer_mut() {
                        layer.cells = snapshot;
                    }
                }
            }
        }
        ed.status = "Cancelado".into();
    });
}
