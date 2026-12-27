//! ASCII Studio — editor de arte ASCII para imagen, vídeo y animación.
//!
//! Toda la lógica vive en Rust: motor de conversión, modelo de celdas/capas,
//! selecciones, historial y exportadores. La UI es Leptos CSR y dibuja con
//! Canvas2D. No hay backend: la app es portable y funciona en cualquier navegador
//! moderno (y dentro de Tauri para el escritorio).

#![allow(unused_braces)]
#![allow(clippy::too_many_arguments)]

mod actions;
mod anim;
mod components;
mod editor;
mod engine;
mod export;
mod icons;
mod io;
mod model;
mod render;
mod scene;
mod tools;
mod video;
mod video_edit;

use std::cell::RefCell;
use std::rc::Rc;

use leptos::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlElement, HtmlInputElement};

use components::menu::MenuBar;
use components::modals::Modals;
use components::options::OptionsBar;
use components::panels::SidePanels;
use components::status::StatusBar;
use components::toolbox::Toolbox;
use components::workspace::{handle_file, Workspace};
use editor::{Ctx, Editor, Modal, PickerDrag};
fn reduced_motion() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok())
        .flatten()
        .map(|query| query.matches())
        .unwrap_or(false)
}

fn is_editing(target: Option<web_sys::EventTarget>) -> bool {
    let Some(target) = target else { return false };
    let Ok(el) = target.dyn_into::<web_sys::Element>() else {
        return false;
    };
    let tag = el.tag_name();
    if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
        return true;
    }
    el.dyn_ref::<HtmlElement>()
        .map(|h| h.is_content_editable())
        .unwrap_or(false)
}

fn install_toolbox_drag(ctx: Ctx) {
    let ctx_move = ctx.clone();
    window_event_listener(ev::pointermove, move |ev| {
        let Some((offset_x, offset_y)) = ctx_move.read(|ed| ed.toolbox_drag) else {
            return;
        };
        let (w, h) = web_sys::window()
            .map(|win| {
                (
                    win.inner_width()
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1200.0) as f32,
                    win.inner_height()
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(800.0) as f32,
                )
            })
            .unwrap_or((1200.0, 800.0));
        let x = (ev.client_x() as f32 - offset_x).clamp(0.0, (w - 60.0).max(0.0));
        let y = (ev.client_y() as f32 - offset_y).clamp(0.0, (h - 80.0).max(0.0));
        ctx_move.with(|ed| {
            ed.toolbox.floating = true;
            ed.toolbox.x = x;
            ed.toolbox.y = y;
        });
    });

    let ctx_up = ctx.clone();
    window_event_listener(ev::pointerup, move |_| {
        if ctx_up.read(|ed| ed.toolbox_drag.is_some()) {
            ctx_up.with(|ed| {
                ed.toolbox_drag = None;
                ed.persist_toolbox();
            });
        }
    });
}

fn install_picker_drag(ctx: Ctx) {
    let ctx_move = ctx.clone();
    window_event_listener(ev::pointermove, move |ev| {
        let drag = ctx_move.read(|ed| ed.picker.as_ref().and_then(|picker| picker.drag));
        let Some((kind, left, top, width, height)) = drag else {
            return;
        };
        ctx_move.with(|ed| match kind {
            PickerDrag::Sv => ed.picker_drag_sv(
                ev.client_x() as f32,
                ev.client_y() as f32,
                left,
                top,
                width,
                height,
            ),
            PickerDrag::Hue => ed.picker_drag_hue(ev.client_x() as f32, left, width),
        });
    });
    let ctx_up = ctx.clone();
    window_event_listener(ev::pointerup, move |_| {
        // Solo toca el estado si había un arrastre del selector. Hacer bump
        // siempre reconstruía la interfaz al soltar el ratón y el navegador
        // suprimía el click de los botones (bienvenida, paneles...).
        let dragging = ctx_up.read(|ed| {
            ed.picker
                .as_ref()
                .is_some_and(|picker| picker.drag.is_some())
        });
        if dragging {
            ctx_up.with(|ed| {
                if let Some(picker) = ed.picker.as_mut() {
                    picker.drag = None;
                }
            });
        }
    });
}

fn install_timeline_ui_drag(ctx: Ctx) {
    let ctx_move = ctx.clone();
    window_event_listener(ev::pointermove, move |ev| {
        if ctx_move.read(|ed| ed.timeline_ui_drag.is_some()) {
            ctx_move.with(|ed| ed.timeline_drag_to(ev.client_x() as f32, ev.client_y() as f32));
        }
    });
    let ctx_up = ctx.clone();
    window_event_listener(ev::pointerup, move |_| {
        if ctx_up.read(|ed| ed.timeline_ui_drag.is_some()) {
            ctx_up.with(|ed| ed.timeline_end_drag());
        }
    });
}

fn install_timeline_drag(ctx: Ctx) {
    let ctx_move = ctx.clone();
    window_event_listener(ev::pointermove, move |ev| {
        if ctx_move.read(|ed| ed.timeline_drag.is_some()) {
            ctx_move.with(|ed| ed.drag_timeline_to(ev.client_x() as f32));
        }
    });
    let ctx_up = ctx.clone();
    window_event_listener(ev::pointerup, move |_| {
        if ctx_up.read(|ed| ed.timeline_drag.is_some()) {
            ctx_up.with(|ed| ed.end_timeline_drag());
        }
    });
}

fn install_keyboard(ctx: Ctx) {
    let ctx_key = ctx.clone();
    window_event_listener(ev::keydown, move |ev| {
        let key = ev.key();
        let ctrl = ev.ctrl_key() || ev.meta_key();
        let shift = ev.shift_key();

        if ctrl && key.eq_ignore_ascii_case("s") {
            ev.prevent_default();
            actions::exec(&ctx_key, actions::Command::SaveProject);
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("o") {
            ev.prevent_default();
            actions::exec(
                &ctx_key,
                if shift {
                    actions::Command::OpenProject
                } else {
                    actions::Command::OpenImage
                },
            );
            return;
        }
        if is_editing(ev.target()) {
            if key == "Escape" {
                if let Some(target) = ev.target() {
                    if let Ok(el) = target.dyn_into::<HtmlElement>() {
                        let _ = el.blur();
                    }
                }
            }
            return;
        }

        if key == " " {
            ev.prevent_default();
            if ev.repeat() {
                return;
            }
            let media = ctx_key.read(|ed| ed.anim.is_some() || ed.video.is_some());
            if media {
                let cmd = ctx_key.read(|ed| {
                    if ed.anim.is_some() {
                        actions::Command::AnimPlayPause
                    } else {
                        actions::Command::VideoPlayPause
                    }
                });
                actions::exec(&ctx_key, cmd);
            } else {
                ctx_key.with(|ed| ed.panning_space = true);
            }
            return;
        }

        if ctrl {
            let handled = match key.to_ascii_lowercase().as_str() {
                "z" => {
                    actions::exec(
                        &ctx_key,
                        if shift {
                            actions::Command::Redo
                        } else {
                            actions::Command::Undo
                        },
                    );
                    true
                }
                "y" => {
                    actions::exec(&ctx_key, actions::Command::Redo);
                    true
                }
                "n" => {
                    actions::exec(
                        &ctx_key,
                        if shift {
                            actions::Command::NewLayer
                        } else {
                            actions::Command::NewDoc
                        },
                    );
                    true
                }
                "e" => {
                    actions::exec(&ctx_key, actions::Command::ExportPng);
                    true
                }
                "a" => {
                    actions::exec(&ctx_key, actions::Command::SelectAll);
                    true
                }
                "d" => {
                    actions::exec(&ctx_key, actions::Command::Deselect);
                    true
                }
                "c" => {
                    actions::exec(
                        &ctx_key,
                        if shift {
                            actions::Command::CopyAscii
                        } else {
                            actions::Command::Copy
                        },
                    );
                    true
                }
                "x" => {
                    actions::exec(&ctx_key, actions::Command::Cut);
                    true
                }
                "v" => {
                    actions::exec(&ctx_key, actions::Command::Paste);
                    true
                }
                "j" => {
                    actions::exec(&ctx_key, actions::Command::DuplicateLayer);
                    true
                }
                "m" => {
                    actions::exec(&ctx_key, actions::Command::MergeDown);
                    true
                }
                "i" if shift => {
                    actions::exec(&ctx_key, actions::Command::InvertSelection);
                    true
                }
                "]" => {
                    actions::exec(&ctx_key, actions::Command::LayerUp);
                    true
                }
                "[" => {
                    actions::exec(&ctx_key, actions::Command::LayerDown);
                    true
                }
                "0" => {
                    actions::exec(&ctx_key, actions::Command::Fit);
                    true
                }
                "1" => {
                    actions::exec(&ctx_key, actions::Command::Zoom100);
                    true
                }
                "=" | "+" => {
                    actions::exec(&ctx_key, actions::Command::ZoomIn);
                    true
                }
                "-" => {
                    actions::exec(&ctx_key, actions::Command::ZoomOut);
                    true
                }
                "'" => {
                    actions::exec(&ctx_key, actions::Command::ToggleGrid);
                    true
                }
                _ => false,
            };
            if handled {
                ev.prevent_default();
            }
            return;
        }

        let media = ctx_key.read(|ed| ed.anim.is_some() || ed.video.is_some());
        let timeline_active = ctx_key.read(|ed| ed.timeline.is_some());
        match key.as_str() {
            "Escape" => {
                let (picker, menu, shape_menu, modal, welcome) = ctx_key.read(|ed| {
                    (
                        ed.picker.is_some(),
                        ed.menu_open,
                        ed.shape_menu.is_some(),
                        ed.modal,
                        ed.show_welcome,
                    )
                });
                if picker {
                    ctx_key.with(|ed| ed.close_picker());
                } else if menu {
                    // El menú se cierra con su propio listener de Escape.
                } else if shape_menu {
                    ctx_key.with(|ed| ed.shape_menu = None);
                } else if modal != Modal::None {
                    ctx_key.with(|ed| ed.modal = Modal::None);
                } else if welcome {
                    ctx_key.with(|ed| ed.show_welcome = false);
                } else {
                    actions::exec(&ctx_key, actions::Command::Deselect);
                }
            }
            "Delete" | "Backspace" => {
                ev.prevent_default();
                if timeline_active {
                    ctx_key.with(|ed| {
                        ed.timeline_delete();
                    });
                } else {
                    actions::exec(&ctx_key, actions::Command::Delete);
                }
            }
            "s" | "S" if timeline_active => {
                ev.prevent_default();
                ctx_key.with(|ed| {
                    ed.timeline_split();
                });
            }
            "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => {
                ev.prevent_default();
                let (anim, video, selected) =
                    ctx_key.read(|ed| (ed.anim.is_some(), ed.video.is_some(), ed.anim_sel_obj));
                let moves_object = anim && selected.is_some();
                if (anim || video) && !moves_object {
                    let delta = match key.as_str() {
                        "ArrowLeft" => -1,
                        "ArrowRight" => 1,
                        _ => 0,
                    };
                    if delta != 0 {
                        let step = if shift { 10 } else { 1 };
                        actions::exec(&ctx_key, actions::Command::FrameStep(delta * step));
                    }
                } else {
                    let d = if shift { 10 } else { 1 };
                    let (dx, dy) = match key.as_str() {
                        "ArrowUp" => (0, -d),
                        "ArrowDown" => (0, d),
                        "ArrowLeft" => (-d, 0),
                        _ => (d, 0),
                    };
                    actions::exec(&ctx_key, actions::Command::Nudge(dx, dy));
                }
            }
            "Home" if media => {
                ev.prevent_default();
                actions::exec(&ctx_key, actions::Command::FrameEdge(true));
            }
            "End" if media => {
                ev.prevent_default();
                actions::exec(&ctx_key, actions::Command::FrameEdge(false));
            }
            "j" | "J" if media => {
                actions::exec(&ctx_key, actions::Command::FrameStep(-1));
            }
            "k" | "K" if media => {
                ctx_key.with(|ed| {
                    if ed.anim.is_some() {
                        ed.pause_anim();
                    } else {
                        ed.pause_video();
                    }
                    ed.status = "Pausa".into();
                });
            }
            "l" | "L" if media => {
                let cmd = ctx_key.read(|ed| {
                    if ed.anim.is_some() {
                        actions::Command::AnimPlayPause
                    } else {
                        actions::Command::VideoPlayPause
                    }
                });
                actions::exec(&ctx_key, cmd);
            }
            "d" => {
                ctx_key.with(|ed| {
                    ed.opts.fg = crate::model::WHITE;
                    ed.opts.bg = crate::model::BLACK;
                    ed.status = "Colores por defecto".into();
                });
            }
            "F1" => {
                ev.prevent_default();
                actions::exec(&ctx_key, actions::Command::Shortcuts);
            }
            "[" => {
                ctx_key.with(|ed| {
                    ed.opts.brush = (ed.opts.brush.saturating_sub(1)).max(1);
                    ed.status = format!("Grosor {}", ed.opts.brush);
                });
            }
            "]" => {
                ctx_key.with(|ed| {
                    ed.opts.brush = (ed.opts.brush + 1).min(12);
                    ed.status = format!("Grosor {}", ed.opts.brush);
                });
            }
            "x" => {
                ctx_key.with(|ed| {
                    std::mem::swap(&mut ed.opts.fg, &mut ed.opts.bg);
                    ed.status = "Colores intercambiados".into();
                });
            }
            "+" | "=" => actions::exec(&ctx_key, actions::Command::ZoomIn),
            "-" => actions::exec(&ctx_key, actions::Command::ZoomOut),
            "0" => actions::exec(&ctx_key, actions::Command::Fit),
            "1" => actions::exec(&ctx_key, actions::Command::Zoom100),
            _ => {
                if actions::apply_tool_shortcut(&ctx_key, &key) {
                    ev.prevent_default();
                }
            }
        }
    });

    let ctx_up = ctx.clone();
    window_event_listener(ev::keyup, move |ev| {
        if ev.key() == " " {
            ctx_up.with(|ed| ed.panning_space = false);
        }
    });
}

#[component]
fn App() -> impl IntoView {
    let editor = Rc::new(RefCell::new(Editor::new()));
    editor.borrow_mut().mark_saved();
    let ctx = Ctx::new(editor);
    provide_context(ctx.clone());

    // Aviso de cierre con cambios sin guardar (coordinado con el backend).
    {
        let ctx_close = ctx.clone();
        crate::io::listen_close_requested(move || {
            ctx_close.with(|ed| ed.modal = Modal::CloseConfirm);
        });
        let ctx_dirty = ctx.clone();
        spawn_local(async move {
            let mut last = false;
            loop {
                gloo_timers::future::TimeoutFuture::new(400).await;
                let dirty = ctx_dirty.ed.borrow().is_dirty();
                if dirty != last {
                    last = dirty;
                    crate::io::set_native_dirty(dirty);
                }
            }
        });
    }

    install_keyboard(ctx.clone());
    install_toolbox_drag(ctx.clone());
    install_timeline_drag(ctx.clone());
    install_timeline_ui_drag(ctx.clone());
    install_picker_drag(ctx.clone());

    // Recalibra los glifos cuando la fuente web ya está disponible.
    let ctx_font = ctx.clone();
    set_timeout(
        move || {
            ctx_font.with(|ed| ed.rebuild_glyphs());
            ctx_font.fit();
        },
        std::time::Duration::from_millis(450),
    );

    // Animación de la selección (hormigas marchando), sin re-render de la UI.
    let ctx_ants = ctx.clone();
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(110).await;
            let ver_now = ctx_ants.ver.get_untracked();
            let (animate, is_import) = ctx_ants.read(|ed| {
                (
                    ed.selection.active && ed.view.show_ants && !reduced_motion(),
                    ed.modal == Modal::Import,
                )
            });
            if animate {
                {
                    let mut ed = ctx_ants.ed.borrow_mut();
                    ed.ant = ed.ant.wrapping_add(1);
                }
                ctx_ants.schedule_redraw();
            }
            if is_import && ctx_ants.preview_ver.get() != ver_now {
                let canvas = ctx_ants.preview_canvas.borrow().clone();
                if let Some(canvas) = canvas {
                    {
                        let ed = ctx_ants.ed.borrow();
                        if ed.source.is_some() {
                            render::draw_import_preview(&canvas, &ed);
                        }
                    }
                    ctx_ants.preview_ver.set(ver_now);
                }
            }
        }
    });

    let ctx_img = ctx.clone();
    let on_image = move |ev: web_sys::Event| {
        if let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    handle_file(&ctx_img, file);
                }
            }
            input.set_value("");
        }
    };

    let ctx_proj = ctx.clone();
    let on_project = move |ev: web_sys::Event| {
        if let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    handle_file(&ctx_proj, file);
                }
            }
            input.set_value("");
        }
    };

    let ctx_video = ctx.clone();
    let on_video = move |ev: web_sys::Event| {
        if let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    handle_file(&ctx_video, file);
                }
            }
            input.set_value("");
        }
    };

    view! {
        <div class="app">
            <MenuBar/>
            <OptionsBar/>
            <div class="main-area">
                <Toolbox/>
                <Workspace/>
                <SidePanels/>
            </div>
            <StatusBar/>
            <Modals/>
            <components::ColorPickerOverlay/>
            <input id="file-image" class="file-input" type="file" accept="image/*" on:change=on_image/>
            <input id="file-project" class="file-input" type="file" accept=".json,.ascs,application/json" on:change=on_project/>
            <input id="file-video" class="file-input" type="file" accept="video/*,.mp4,.webm,.mov,.m4v,.mkv,.ogv" on:change=on_video/>
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
