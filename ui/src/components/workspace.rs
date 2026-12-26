//! Mesa de trabajo: pestañas, lienzo, reglas, atajos de ratón y zona de arrastre.

use std::cell::Cell;
use std::rc::Rc;

use leptos::*;
use wasm_bindgen::JsCast;
use web_sys::{File, MouseEvent, ResizeObserver};

use crate::actions::{self, Command};
use crate::components::icon;
use crate::components::timeline::TimelineBar;
use crate::editor::{Ctx, Modal, PanelTab};
use crate::engine::ConvertMode;
use crate::io;
use crate::tools::{self, ShapeKind};

pub fn handle_file(ctx: &Ctx, file: File) {
    let name = file.name();
    let lower = name.to_lowercase();
    if lower.ends_with(".mp4")
        || lower.ends_with(".webm")
        || lower.ends_with(".mov")
        || lower.ends_with(".m4v")
        || lower.ends_with(".ogv")
        || lower.ends_with(".avi")
        || lower.ends_with(".mkv")
    {
        handle_video(ctx, file);
    } else if lower.ends_with(".json") || lower.ends_with(".ascs") || lower.ends_with(".ascs.json")
    {
        let ctx2 = ctx.clone();
        io::read_project(file, move |result| match result {
            Ok(project) => {
                ctx2.with(|ed| {
                    ed.doc = project.doc;
                    ed.import = project.import;
                    ed.anim = project.anim;
                    if ed.anim.is_some() {
                        ed.panel = PanelTab::Anim;
                        ed.anim_frame = 0;
                        ed.anim_sel_obj = None;
                        ed.anim_playing = false;
                        ed.apply_anim_frame(0);
                    }
                    ed.rebuild_glyphs();
                    let (w, h) = (ed.doc.width, ed.doc.height);
                    ed.selection.reset(w, h);
                    ed.show_welcome = false;
                    ed.modal = Modal::None;
                    ed.mark_saved();
                    ed.status = "Proyecto abierto".into();
                });
                crate::io::set_native_dirty(false);
                ctx2.fit();
            }
            Err(e) => {
                ctx2.with(|ed| ed.status = e);
            }
        });
    } else {
        let ctx2 = ctx.clone();
        io::load_image(file, move |result| match result {
            Ok((data, _w, _h, name)) => {
                ctx2.with(|ed| ed.set_source(data, name));
                ctx2.bump();
            }
            Err(e) => {
                ctx2.with(|ed| ed.status = e);
            }
        });
    }
}

fn handle_video(ctx: &Ctx, file: File) {
    let (mut settings, aspect, fps, fast, seq) = ctx.with(|ed| {
        let seq = ed.begin_video_import();
        (
            ed.import.clone(),
            ed.doc.aspect,
            ed.video_fps,
            ed.video_fast,
            seq,
        )
    });
    if fast {
        // El modo tono es mucho más rápido por fotograma; el shape-match
        // detallado queda disponible desactivando la captura rápida.
        settings.mode = ConvertMode::Tone;
    }
    ctx.with(|ed| ed.status = "Analizando vídeo… 0%".into());

    let ctx_cancel = ctx.clone();
    let ctx_progress = ctx.clone();
    let ctx_done = ctx.clone();
    // No re-renderizar por cada fotograma: como mucho ~12 veces por segundo.
    let last_update = Rc::new(Cell::new(0.0f64));
    io::load_video(
        file,
        &settings,
        aspect,
        fps,
        move || ctx_cancel.read(|ed| ed.video_import_cancelled(seq)),
        move |done, total| {
            let now = js_sys::Date::now();
            if done >= total || now - last_update.get() >= 80.0 {
                last_update.set(now);
                let pct = done.saturating_mul(100).checked_div(total).unwrap_or(0);
                ctx_progress.with(|ed| {
                    if ed.video_import_seq == seq {
                        ed.status = format!("Analizando vídeo… {done}/{total} ({pct}%)");
                    }
                });
            }
        },
        move |result| {
            ctx_done.with(|ed| match result {
                Ok(clip) => {
                    ed.finish_video_import(seq);
                    ed.load_video_clip(clip);
                }
                Err(e) if e == io::VIDEO_IMPORT_CANCELLED => {
                    ed.finish_video_import(seq);
                    if ed.video_import_seq == seq {
                        ed.status = "Análisis de vídeo cancelado".into();
                    }
                }
                Err(e) => {
                    ed.finish_video_import(seq);
                    ed.status = e;
                }
            });
            ctx_done.fit();
        },
    );
}

#[component]
pub fn Workspace() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let drag_over = create_rw_signal(false);
    let canvas_ref = ctx.canvas;

    // Ajuste inicial y observador de tamaño. Se hace tras el montaje para que el
    // lienzo ya tenga medidas reales; sin efectos reactivos que puedan quedar
    // huérfanos si el árbol se vuelve a renderizar.
    let ctx_init = ctx.clone();
    request_animation_frame(move || {
        let ctx2 = ctx_init.clone();
        request_animation_frame(move || {
            ctx2.fit();
            if let Some(canvas) = ctx2.canvas.get() {
                let ctx_resize = ctx2.clone();
                let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                    ctx_resize.schedule_redraw();
                });
                if let Ok(observer) = ResizeObserver::new(cb.as_ref().unchecked_ref()) {
                    observer.observe(&canvas);
                    std::mem::forget(observer);
                }
                cb.forget();
            }
        });
    });

    let ctx_down = ctx.clone();
    let on_down = move |ev: web_sys::PointerEvent| {
        ev.prevent_default();
        ctx_down.with(|ed| ed.shape_menu = None);
        let mouse: &MouseEvent = ev.unchecked_ref();
        let (x, y) = (mouse.offset_x(), mouse.offset_y());
        let rulers = ctx_down.read(|ed| ed.view.show_rulers);
        if rulers && (x < 20 || y < 20) {
            return;
        }
        if let Some(target) = ev.current_target() {
            if let Ok(el) = target.dyn_into::<web_sys::Element>() {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
        }
        tools::on_down(
            &ctx_down,
            x as f32,
            y as f32,
            mouse.shift_key(),
            mouse.alt_key(),
            mouse.button() == 1,
        );
    };

    let ctx_move = ctx.clone();
    let on_move = move |ev: web_sys::PointerEvent| {
        let mouse: &MouseEvent = ev.unchecked_ref();
        tools::on_move(&ctx_move, mouse.offset_x() as f32, mouse.offset_y() as f32);
    };

    let ctx_up = ctx.clone();
    let on_up = move |ev: web_sys::PointerEvent| {
        let mouse: &MouseEvent = ev.unchecked_ref();
        tools::on_up(&ctx_up, mouse.offset_x() as f32, mouse.offset_y() as f32);
    };

    let ctx_wheel = ctx.clone();
    let on_wheel = move |ev: web_sys::WheelEvent| {
        ev.prevent_default();
        let mouse: &MouseEvent = ev.unchecked_ref();
        let factor = if ev.delta_y() < 0.0 { 1.14 } else { 0.88 };
        let (x, y) = (mouse.offset_x() as f32, mouse.offset_y() as f32);
        ctx_wheel.with(|ed| ed.zoom_at(factor, x, y));
    };

    let ctx_shape_menu = ctx.clone();
    let on_context = move |ev: web_sys::MouseEvent| {
        ev.prevent_default();
        let (x, y) = (ev.offset_x() as f32, ev.offset_y() as f32);
        ctx_shape_menu.with(|ed| {
            ed.shape_menu = if ed.tool == tools::Tool::Shape {
                Some((x, y))
            } else {
                None
            };
        });
    };

    let ctx_drop = ctx.clone();
    let on_drop = move |ev: web_sys::DragEvent| {
        ev.prevent_default();
        drag_over.set(false);
        if let Some(dt) = ev.data_transfer() {
            if let Some(files) = dt.files() {
                for i in 0..files.length() {
                    if let Some(file) = files.get(i) {
                        handle_file(&ctx_drop, file);
                        break;
                    }
                }
            }
        }
    };

    let ctx_name = ctx.clone();
    let doc_name = move || {
        let _ = ver.get();
        ctx_name.read(|ed| ed.doc.name.clone())
    };
    let ctx_dims = ctx.clone();
    let doc_dims = move || {
        let _ = ver.get();
        ctx_dims.read(|ed| {
            format!(
                "{}×{} · {} capas",
                ed.doc.width,
                ed.doc.height,
                ed.doc.layers.len()
            )
        })
    };
    let ctx_welcome = ctx.clone();
    let welcome = move || {
        let _ = ver.get();
        if !ctx_welcome.read(|ed| ed.show_welcome) {
            return ().into_view();
        }
        let ctx_new = ctx_welcome.clone();
        let ctx_keys = ctx_welcome.clone();
        let ctx_close_x = ctx_welcome.clone();
        let ctx_close = ctx_welcome.clone();
        let ctx_defer = ctx_welcome.clone();
        view! {
            <div class="welcome" on:click=move |_| {
                let ctx = ctx_defer.clone();
                leptos::set_timeout(move || ctx.with(|ed| ed.show_welcome = false), std::time::Duration::from_millis(0));
            }>
                <div class="welcome-card" on:click=move |ev| ev.stop_propagation()>
                    <button
                        class="welcome-close"
                        title="Cerrar la bienvenida y editar"
                        aria-label="Cerrar la bienvenida"
                        on:click=move |_| ctx_close_x.with(|ed| ed.show_welcome = false)
                    >
                        {icon("close")}
                    </button>
                    <div class="welcome-kicker">"INFERNAL STUDIO · MÓDULO 03"</div>
                    <h1 class="welcome-title">"ASCII"<span>"STUDIO"</span></h1>
                    <p class="welcome-lead">
                        "Editor de arte ASCII para imagen, vídeo y animación. Motor shape-match calibrado, capas, selección inteligente, glifos animados y exportación para terminal, web y vídeo."
                    </p>
                    <div class="welcome-actions">
                        <button class="btn primary big" on:click=move |ev| {
                            ev.stop_propagation();
                            actions::pick_quick("image");
                        }>
                            {icon("image")}
                            <span>"Abrir imagen"</span>
                        </button>
                        <button class="btn big" on:click=move |ev| {
                            ev.stop_propagation();
                            actions::pick_quick("video");
                        }>
                            {icon("film")}
                            <span>"Abrir vídeo"</span>
                        </button>
                        <button class="btn big" on:click=move |_| actions::exec(&ctx_new, Command::NewDoc)>
                            {icon("plus")}
                            <span>"Nuevo documento"</span>
                        </button>
                        <button class="btn ghost big" on:click=move |_| actions::exec(&ctx_keys, Command::Shortcuts)>
                            {icon("shortcuts")}
                            <span>"Atajos"</span>
                        </button>
                    </div>
                    <div class="welcome-tags">
                        <span>"SHAPE MATCH"</span>
                        <span>"CAPAS + MEZCLAS"</span>
                        <span>"GLIFOS ANIMADOS"</span>
                        <span>"GIF · WEBM · PNG"</span>
                    </div>
                    <div class="welcome-drop">
                        "Arrastra un PNG, JPG, WebP, un vídeo MP4/WebM o un proyecto .ascs.json a la mesa de trabajo"
                    </div>
                    <button class="welcome-dismiss" on:click=move |_| {
                        ctx_close.with(|ed| ed.show_welcome = false);
                    }>
                        "Explorar el documento de ejemplo →"
                    </button>
                </div>
            </div>
        }
        .into_view()
    };

    let ctx_cursor = ctx.clone();
    let cursor_class = move || {
        let _ = ver.get();
        let tool = ctx_cursor.read(|ed| ed.tool);
        let c = match tool {
            tools::Tool::Move => "cursor-move",
            tools::Tool::Hand => "cursor-grab",
            tools::Tool::Zoom => "cursor-zoom",
            tools::Tool::Eyedropper => "cursor-pick",
            _ => "cursor-cross",
        };
        format!("workspace-canvas {c}")
    };

    let ctx_hud = ctx.clone();
    let ctx_tl = ctx.clone();
    // Memo: la barra del timeline no debe reconstruirse en cada fotograma;
    // solo aparece o desaparece cuando hay timeline o animación activa.
    let timeline_visible = create_memo(move |_| {
        let _ = ver.get();
        ctx_tl.read(|ed| ed.timeline.is_some() && ed.anim.is_none())
    });
    view! {
        <section class="workspace">
            <div class="tabbar">
                <div class="doc-tab active">
                    <span class="doc-dot"></span>
                    <span class="doc-tab-name">{doc_name}</span>
                    <span class="doc-tab-dims">{doc_dims}</span>
                </div>
                <button class="tab-add" title="Nuevo documento" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::NewDoc)
                }>{icon("plus")}</button>
                <div class="tabbar-fill"></div>
                <span class="tabbar-hint">"Espacio + arrastrar para mover · rueda para zoom"</span>
            </div>
            <div
                class="workspace-stage"
                class:drag-over=move || drag_over.get()
                on:contextmenu=on_context
                on:dragover=move |ev| {
                    ev.prevent_default();
                    drag_over.set(true);
                }
                on:dragleave=move |_| drag_over.set(false)
                on:drop=on_drop
            >
                <canvas
                    id="workspace-canvas"
                    class=cursor_class
                    tabindex="0"
                    node_ref=canvas_ref
                    on:pointerdown=on_down
                    on:pointermove=on_move
                    on:pointerup=on_up.clone()
                    on:pointercancel=on_up
                    on:wheel=on_wheel
                    on:contextmenu=move |ev| ev.prevent_default()
                ></canvas>
                {welcome}
                {{
                    let ctx_menu = ctx.clone();
                    move || {
                        let _ = ver.get();
                        let Some((x, y)) = ctx_menu.read(|ed| ed.shape_menu) else {
                            return ().into_view();
                        };
                        let ctx_click = ctx_menu.clone();
                        view! {
                            <div
                                class="shape-menu"
                                style=format!("left:{x}px;top:{y}px")
                                on:pointerdown=move |ev| ev.stop_propagation()
                                on:contextmenu=move |ev| ev.prevent_default()
                            >
                                <div class="shape-menu-title">"FORMA"</div>
                                {ShapeKind::ALL
                                    .iter()
                                    .map(|kind| {
                                        let kind = *kind;
                                        let ctx_pick = ctx_click.clone();
                                        view! {
                                            <button
                                                class="shape-menu-item"
                                                on:click=move |_| {
                                                    ctx_pick.with(|ed| {
                                                        ed.opts.shape = kind;
                                                        ed.shape_menu = None;
                                                        ed.tool = tools::Tool::Shape;
                                                        ed.status = format!("Forma: {}", kind.label());
                                                    });
                                                }
                                            >
                                                {kind.label()}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                                <div class="shape-menu-hint">
                                    "Clic derecho en el lienzo para cambiar de forma"
                                </div>
                            </div>
                        }
                        .into_view()
                    }
                }}
                <div class="drop-badge">"SUELTA PARA IMPORTAR"</div>
                <div class="stage-hud">
                    <span class="hud-cell">{move || {
                        let _ = ver.get();
                        match ctx_hud.read(|ed| ed.hover) {
                            Some((x, y)) => format!("X {x}  Y {y}"),
                            None => "—".into(),
                        }
                    }}</span>
                    <span class="hud-sep"></span>
                    <span class="hud-char">{move || {
                        let _ = ver.get();
                        let cell = ctx.read(|ed| ed.active_cell());
                        if cell.a > 0 { format!("'{}' {}", cell.ch, crate::engine::hex(cell.fg)) } else { "celda vacía".into() }
                    }}</span>
                </div>
            </div>
            {move || {
                if timeline_visible.get() {
                    view! { <TimelineBar/> }.into_view()
                } else {
                    ().into_view()
                }
            }}
        </section>
    }
}
