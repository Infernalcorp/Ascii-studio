//! Barra de estado inferior.

use leptos::*;

use crate::editor::Ctx;
use crate::engine;

#[component]
pub fn StatusBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_left = ctx.clone();
    let left = move || {
        let _ = ver.get();
        ctx_left.read(|ed| {
            let sel = ed.selection_summary();
            format!("{} · {} · {}", ed.tool.label(), sel, ed.status)
        })
    };
    let ctx_right = ctx.clone();
    let right = move || {
        let _ = ver.get();
        let (w, h, zoom, grid, fg, undo, redo) = ctx_right.read(|ed| {
            let (undo, redo) = if ed.anim.is_some() {
                (ed.anim_history.len(), ed.anim_future.len())
            } else {
                (
                    ed.history.undo_labels().len(),
                    ed.history.redo_labels().len(),
                )
            };
            (
                ed.doc.width,
                ed.doc.height,
                ed.view.zoom,
                ed.view.show_grid,
                ed.opts.fg,
                undo,
                redo,
            )
        });
        let fg_hex = engine::hex(fg);
        view! {
            <span class="status-item">{format!("{w} × {h} celdas")}</span>
            <span class="status-item">
                {format!("{:.0}% · rejilla {}", zoom * 100.0, if grid { "on" } else { "off" })}
            </span>
            <span class="status-item">
                <span class="status-swatch" style=format!("background:{fg_hex}")></span>
            </span>
            <span class="status-item history-state">
                {format!("{undo} deshacer · {redo} rehacer")}
            </span>
        }
    };

    let ctx_cancel = ctx.clone();
    view! {
        <footer class="statusbar">
            <div class="status-left">
                <span class="status-pulse"></span>
                <span role="status" aria-live="polite">{left}</span>
                {move || {
                    let _ = ver.get();
                    if ctx_cancel.read(|ed| ed.video_import_active) {
                        let c = ctx_cancel.clone();
                        view! {
                            <button
                                class="status-cancel"
                                title="Detener el análisis del vídeo"
                                on:click=move |_| c.with(|ed| ed.cancel_video_import())
                            >
                                "✕ Cancelar análisis"
                            </button>
                        }
                        .into_view()
                    } else {
                        ().into_view()
                    }
                }}
            </div>
            <div class="status-right">{right}</div>
        </footer>
    }
}
