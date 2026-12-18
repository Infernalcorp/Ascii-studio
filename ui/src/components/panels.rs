//! Paneles laterales: capas, ajustes, historial y exportación.

use leptos::*;
use wasm_bindgen::JsCast;

use std::cell::Cell;
use std::rc::Rc;

use crate::actions::{self, Command};
use crate::components::{check_box, color_field, icon, select_field, slider, text_field};
use crate::editor::{Ctx, PanelTab};
use crate::engine::{ColorMode, ConvertMode, Dither, CHARSETS, PALETTES};
use crate::model::Blend;

fn tab_button(ctx: &Ctx, tab: PanelTab, label: &'static str, icon_name: &'static str) -> View {
    let ctx2 = ctx.clone();
    let ctx3 = ctx.clone();
    view! {
        <button
            class="panel-tab"
            class:active=move || {
                let _ = ctx3.ver.get();
                ctx3.read(|ed| ed.panel == tab)
            }
            on:click=move |_| ctx2.with(|ed| ed.panel = tab)
        >
            {icon(icon_name)}
            <span>{label}</span>
        </button>
    }
    .into_view()
}

#[component]
pub fn SidePanels() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_body = ctx.clone();
    // Solo reacciona al cambio de pestaña: los repintados por fotograma no
    // reconstruyen el panel ni cierran sus desplegables.
    let panel = create_memo(move |_| {
        let _ = ver.get();
        ctx_body.read(|ed| ed.panel)
    });

    view! {
        <aside class="panels">
            <div class="panel-tabs">
                {tab_button(&ctx, PanelTab::Layers, "Capas", "layers")}
                {tab_button(&ctx, PanelTab::Adjust, "Ajustes", "sliders")}
                {tab_button(&ctx, PanelTab::History, "Historial", "history")}
                {tab_button(&ctx, PanelTab::Anim, "Animación", "timeline")}
            </div>
            <div class="panel-scroll">
                <Show when=move || panel.get() == PanelTab::Layers><LayersPanel/></Show>
                <Show when=move || panel.get() == PanelTab::Adjust><AdjustPanel/></Show>
                <Show when=move || panel.get() == PanelTab::History><HistoryPanel/></Show>
                <Show when=move || panel.get() == PanelTab::Anim><AnimPanel/></Show>
            </div>
            <div class="panel-footer">
                <span class="panel-footer-dot"></span>
                <span>{move || {
                    let _ = ver.get();
                    ctx.read(|ed| ed.status.clone())
                }}</span>
            </div>
        </aside>
    }
}

#[component]
fn LayerThumb(index: usize) -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let _ = ctx.ver.get();
    let (cells, opacity) = ctx.read(|ed| {
        let Some(layer) = ed.doc.layers.get(index) else {
            return (Vec::new(), 1.0f32);
        };
        let cols = 22usize;
        let rows = 15usize;
        let mut out = Vec::new();
        for y in 0..rows {
            for x in 0..cols {
                let sx = x * ed.doc.width / cols;
                let sy = y * ed.doc.height / rows;
                let c = layer.at(
                    sx.min(ed.doc.width - 1),
                    sy.min(ed.doc.height - 1),
                    ed.doc.width,
                );
                if c.a > 0 || c.ba > 0 {
                    out.push((x, y, if c.a > 0 { c.fg } else { c.bg }, c.a.max(c.ba)));
                }
            }
        }
        (out, layer.opacity)
    });
    let rects = cells
        .into_iter()
        .map(|(x, y, fg, a)| {
            view! {
                <rect
                    x=x.to_string()
                    y=y.to_string()
                    width="1.02"
                    height="1.02"
                    fill=crate::engine::hex(fg)
                    opacity=format!("{:.2}", (a as f32 / 255.0) * opacity)
                />
            }
        })
        .collect_view();
    view! {
        <svg class="layer-thumb" viewBox="0 0 22 15" preserveAspectRatio="none">
            {rects}
        </svg>
    }
}

#[component]
fn LayersPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let ctx_list = ctx.clone();
    let list = move || {
        let _ = ver.get();
        let rows = ctx_list.read(|ed| {
            let rows: Vec<(usize, String, bool, bool, f32, Blend)> = ed
                .doc
                .layers
                .iter()
                .enumerate()
                .map(|(i, l)| (i, l.name.clone(), l.visible, l.locked, l.opacity, l.blend))
                .collect();
            rows
        });
        rows.into_iter()
            .rev()
            .map(|(i, name, visible, locked, opacity, blend)| {
                let ctx_row = ctx_list.clone();
                let ctx_row_class = ctx_row.clone();
                let name_cb = name.clone();
                let ctx_eye = ctx_list.clone();
                let ctx_lock = ctx_list.clone();
                let ctx_ver = ver;
                let ctx_name = ctx_list.clone();
                view! {
                    <div
                        class="layer-row"
                        class:active=move || {
                            let _ = ctx_ver.get();
                            ctx_row_class.read(|ed| ed.doc.active == i)
                        }
                        on:click=move |_| ctx_row.with(|ed| ed.doc.active = i)
                    >
                        <button
                            class="layer-icon-btn"
                            title=if visible { "Ocultar capa" } else { "Mostrar capa" }
                            on:click=move |ev| {
                                ev.stop_propagation();
                                actions::set_layer_visibility(&ctx_eye, i, !visible);
                            }
                        >
                            {if visible { icon("eye") } else { icon("eye-off") }}
                        </button>
                        <LayerThumb index=i/>
                        <div class="layer-info">
                            <span
                                class="layer-name"
                                on:dblclick=move |ev| {
                                    ev.stop_propagation();
                                    if let Some(win) = web_sys::window() {
                                        if let Ok(Some(new_name)) = win.prompt_with_message_and_default("Nombre de la capa", &name_cb) {
                                            let trimmed = new_name.trim().to_string();
                                            if !trimmed.is_empty() {
                                                ctx_name.with(|ed| {
                                                    if let Some(l) = ed.doc.layers.get_mut(i) { l.name = trimmed; }
                                                });
                                            }
                                        }
                                    }
                                }
                            >{name}</span>
                            <span class="layer-sub">{format!("{} · {:.0}%", blend.label(), opacity * 100.0)}</span>
                        </div>
                        <button
                            class="layer-icon-btn"
                            title=if locked { "Desbloquear" } else { "Bloquear" }
                            on:click=move |ev| {
                                ev.stop_propagation();
                                actions::set_layer_locked(&ctx_lock, i, !locked);
                            }
                        >
                            {if locked { icon("lock") } else { icon("unlock") }}
                        </button>
                    </div>
                }
            })
            .collect_view()
    };

    let ctx_controls = ctx.clone();
    let controls = move || {
        let _ = ver.get();
        let (active, name, blend, opacity, count) = ctx_controls.read(|ed| {
            let l = ed.doc.active_layer();
            (
                ed.doc.active,
                l.map(|l| l.name.clone()).unwrap_or_default(),
                l.map(|l| l.blend).unwrap_or(Blend::Normal),
                l.map(|l| l.opacity).unwrap_or(1.0),
                ed.doc.layers.len(),
            )
        });
        let ctx_blend = ctx_controls.clone();
        let ctx_opacity = ctx_controls.clone();
        view! {
            <div class="panel-section">
                <div class="section-head">
                    <span>"Capa activa"</span>
                    <span class="section-meta">{format!("{} / {}", active + 1, count)}</span>
                </div>
                <div class="section-name">{name}</div>
                <label class="ctl ctl-select">
                    <span class="ctl-label">Mezcla</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                            if let Some(b) = Blend::ALL.get(v) {
                                ctx_blend.with(|ed| {
                                    if let Some(l) = ed.doc.active_layer_mut() { l.blend = *b; }
                                });
                            }
                        }
                    }>
                        {Blend::ALL.into_iter().enumerate().map(|(i, b)| view! {
                            <option value=i.to_string() selected=b == blend>{b.label()}</option>
                        }).collect_view()}
                    </select>
                </label>
                <label class="ctl ctl-slider">
                    <span class="ctl-label">Opacidad</span>
                    <input
                        type="range"
                        min="0"
                        max="100"
                        prop:value=format!("{:.0}", opacity * 100.0)
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                ctx_opacity.with(|ed| {
                                    if let Some(l) = ed.doc.active_layer_mut() { l.opacity = (v / 100.0).clamp(0.0, 1.0); }
                                });
                            }
                        }
                    />
                    <span class="ctl-value">{format!("{:.0}%", opacity * 100.0)}</span>
                </label>
            </div>
        }
    };

    view! {
        <div class="panel-content">
            <div class="layers-toolbar">
                {crate::components::icon_button("plus", "Nueva capa", Command::NewLayer, &ctx)}
                {crate::components::icon_button("copy", "Duplicar capa", Command::DuplicateLayer, &ctx)}
                {crate::components::icon_button("trash", "Eliminar capa", Command::DeleteLayer, &ctx)}
                {crate::components::icon_button("merge", "Fusionar hacia abajo", Command::MergeDown, &ctx)}
                {crate::components::icon_button("flatten", "Aplanar", Command::Flatten, &ctx)}
                {crate::components::icon_button("up", "Subir capa", Command::LayerUp, &ctx)}
                {crate::components::icon_button("down", "Bajar capa", Command::LayerDown, &ctx)}
            </div>
            <div class="layer-list">{list}</div>
            {controls}
        </div>
    }
}

#[component]
fn AdjustPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_info = ctx.clone();
    let source_info = move || {
        let _ = ver.get();
        ctx_info.read(|ed| match &ed.source {
            Some(s) => format!("{} · {}×{} px", s.name, s.data.width(), s.data.height()),
            None => "Sin imagen fuente. La reconversión no está disponible.".into(),
        })
    };

    let ctx_sel = ctx.clone();
    let charset_options = move || {
        let _ = ver.get();
        let current = ctx_sel.read(|ed| ed.import.charset);
        let mut options: Vec<View> = CHARSETS
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let selected = i == current;
                view! {
                    <option value=i.to_string() selected=selected>{c.name}</option>
                }
                .into_view()
            })
            .collect();
        options.push(
            view! { <option value="custom" selected=current == usize::MAX>"Personalizado…"</option> }
                .into_view(),
        );
        options
    };

    let ctx_charset = ctx.clone();
    let change_charset = move |ev: web_sys::Event| {
        let value = event_target_value(&ev);
        ctx_charset.with(|ed| {
            if value == "custom" {
                ed.import.charset = usize::MAX;
            } else if let Ok(v) = value.parse::<usize>() {
                ed.import.charset = v;
            }
        });
    };

    let ctx_custom = ctx.clone();
    let custom = move || {
        let _ = ver.get();
        let (is_custom, text) =
            ctx_custom.read(|ed| (ed.import.charset == usize::MAX, ed.import.custom.clone()));
        if is_custom {
            view! {
                {text_field(&ctx_custom, "Glifos", text, true, |ed, v| ed.import.custom = v)}
            }
            .into_view()
        } else {
            ().into_view()
        }
    };

    let ctx_doc = ctx.clone();
    let doc_info = move || {
        let _ = ver.get();
        ctx_doc.read(|ed| {
            format!(
                "{} × {} celdas · {} capas",
                ed.doc.width,
                ed.doc.height,
                ed.doc.layers.len()
            )
        })
    };

    let export_scale = ctx.read(|ed| ed.export_scale);
    let export_transparent = ctx.read(|ed| ed.export_transparent);
    let ctx_scale = ctx.clone();

    view! {
        <div class="panel-content">
            <div class="panel-section">
                <div class="section-head"><span>"Fuente"</span></div>
                <div class="section-note">{source_info}</div>
                <div class="btn-row">
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ImportSettings)
                    }>"Ajustes…"</button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::Reconvert)
                    }>"Reconvertir"</button>
                </div>
            </div>

            <div class="panel-section">
                <div class="section-head"><span>"Motor de conversión"</span></div>
                <label class="ctl ctl-select">
                    <span class="ctl-label">Juego de glifos</span>
                    <select on:change=change_charset>{charset_options}</select>
                </label>
                {custom}
                {select_field(
                    &ctx,
                    "Modo",
                    ConvertMode::ALL.iter().enumerate().map(|(i, m)| (m.label(), i as i32)).collect(),
                    ConvertMode::ALL.iter().position(|m| *m == ctx.read(|ed| ed.import.mode)).unwrap_or(0) as i32,
                    |ed, v| ed.import.mode = ConvertMode::ALL[v.clamp(0, 4) as usize],
                )}
                {select_field(
                    &ctx,
                    "Dithering",
                    Dither::ALL.iter().enumerate().map(|(i, d)| (d.label(), i as i32)).collect(),
                    Dither::ALL.iter().position(|d| *d == ctx.read(|ed| ed.import.dither)).unwrap_or(0) as i32,
                    |ed, v| ed.import.dither = Dither::ALL[v.clamp(0, 2) as usize],
                )}
                {select_field(
                    &ctx,
                    "Color",
                    ColorMode::ALL.iter().enumerate().map(|(i, c)| (c.label(), i as i32)).collect(),
                    ColorMode::ALL.iter().position(|c| *c == ctx.read(|ed| ed.import.color_mode)).unwrap_or(0) as i32,
                    |ed, v| ed.import.color_mode = ColorMode::ALL[v.clamp(0, 4) as usize],
                )}
                {select_field(
                    &ctx,
                    "Paleta",
                    PALETTES.iter().enumerate().map(|(i, p)| (p.name, i as i32)).collect(),
                    ctx.read(|ed| ed.import.palette as i32),
                    |ed, v| ed.import.palette = v.max(0) as usize,
                )}
                {slider(&ctx, "Columnas", ctx.read(|ed| ed.import.columns as i32), 40, 320, |ed, v| ed.import.columns = v as u32)}
                {slider(&ctx, "Brillo", ctx.read(|ed| ed.import.brightness), -100, 100, |ed, v| ed.import.brightness = v)}
                {slider(&ctx, "Contraste", ctx.read(|ed| ed.import.contrast), -100, 100, |ed, v| ed.import.contrast = v)}
                {slider(&ctx, "Saturación", ctx.read(|ed| ed.import.saturation), -100, 100, |ed, v| ed.import.saturation = v)}
                {slider(&ctx, "Gamma", ctx.read(|ed| ed.import.gamma), 20, 300, |ed, v| ed.import.gamma = v)}
                {check_box(&ctx, "Invertir tonos", ctx.read(|ed| ed.import.invert), |ed, v| ed.import.invert = v)}
                {check_box(&ctx, "Quitar fondo", ctx.read(|ed| ed.import.remove_bg), |ed, v| ed.import.remove_bg = v)}
                {slider(&ctx, "Tolerancia de fondo", ctx.read(|ed| ed.import.bg_tolerance as i32), 0, 100, |ed, v| ed.import.bg_tolerance = v as u32)}
            </div>

            <div class="panel-section">
                <div class="section-head"><span>"Documento"</span></div>
                <div class="section-note">{doc_info}</div>
                {text_field(&ctx, "Nombre", ctx.read(|ed| ed.doc.name.clone()), true, |ed, v| ed.doc.name = v)}
                {color_field(&ctx, "Fondo", ctx.read(|ed| ed.doc.bg), |ed, c| ed.doc.bg = c)}
                <label class="ctl ctl-slider">
                    <span class="ctl-label">Aspecto</span>
                    <input
                        type="range"
                        min="50"
                        max="100"
                        prop:value=format!("{:.0}", ctx.read(|ed| ed.doc.aspect) * 100.0)
                        on:input={
                            let ctx = ctx.clone();
                            move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                    ctx.with(|ed| ed.doc.aspect = (v / 100.0).clamp(0.5, 1.0));
                                }
                            }
                        }
                    />
                    <span class="ctl-value">{format!("{:.0}%", ctx.read(|ed| ed.doc.aspect) * 100.0)}</span>
                </label>
                <button class="btn small full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::ResizeCanvas)
                }>"Tamaño del lienzo…"</button>
                <div class="section-head" style="margin-top:14px"><span>"Exportar PNG"</span></div>
                <label class="ctl ctl-select" title="Multiplicador de resolución del PNG">
                    <span class="ctl-label">"Escala"</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<u32>() {
                            ctx_scale.with(|ed| ed.export_scale = v.clamp(1, 6));
                        }
                    }>
                        {[1u32, 2, 3, 4, 6].into_iter().map(|scale| {
                            let selected = scale == export_scale;
                            view! {
                                <option value=scale.to_string() selected=selected>{format!("{scale}x")}</option>
                            }
                        }).collect_view()}
                    </select>
                </label>
                {check_box(&ctx, "Fondo transparente", export_transparent, |ed, v| ed.export_transparent = v)}
            </div>
        </div>
    }
}

#[component]
fn HistoryPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_list = ctx.clone();
    let list = move || {
        let _ = ver.get();
        let (undo, redo) = ctx_list.read(|ed| {
            if ed.anim.is_some() {
                (
                    ed.anim_history
                        .iter()
                        .map(|(label, _)| label.clone())
                        .rev()
                        .collect::<Vec<_>>(),
                    ed.anim_future
                        .iter()
                        .map(|(label, _)| label.clone())
                        .rev()
                        .collect::<Vec<_>>(),
                )
            } else {
                (ed.history.undo_labels(), ed.history.redo_labels())
            }
        });
        let ctx_u = ctx_list.clone();
        let ctx_r = ctx_list.clone();
        view! {
            <div class="panel-content">
                <div class="panel-section">
                    <div class="section-head"><span>"Deshacer"</span><span class="section-meta">{undo.len()}</span></div>
                    <div class="history-list">
                        {if undo.is_empty() {
                            view! { <div class="empty-note">"Aún no hay pasos."</div> }.into_view()
                        } else {
                            undo.into_iter().enumerate().map(|(i, label)| {
                                let ctx = ctx_u.clone();
                                view! {
                                    <button class="history-item" on:click=move |_| {
                                        ctx.with(|ed| {
                                            for _ in 0..=i {
                                                ed.undo();
                                            }
                                        });
                                    }>
                                        {icon("undo")}
                                        <span>{label}</span>
                                    </button>
                                }
                            }).collect_view().into_view()
                        }}
                    </div>
                </div>
                <div class="panel-section">
                    <div class="section-head"><span>"Rehacer"</span><span class="section-meta">{redo.len()}</span></div>
                    <div class="history-list">
                        {if redo.is_empty() {
                            view! { <div class="empty-note">"Nada que rehacer."</div> }.into_view()
                        } else {
                            redo.into_iter().enumerate().map(|(i, label)| {
                                let ctx = ctx_r.clone();
                                view! {
                                    <button class="history-item" on:click=move |_| {
                                        ctx.with(|ed| {
                                            for _ in 0..=i {
                                                ed.redo();
                                            }
                                        });
                                    }>
                                        {icon("redo")}
                                        <span>{label}</span>
                                    </button>
                                }
                            }).collect_view().into_view()
                        }}
                    </div>
                </div>
            </div>
        }
    };
    view! { {list} }
}

#[component]
fn VideoPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let ctx_info = ctx.clone();
    let info = move || {
        let _ = ver.get();
        ctx_info.read(|ed| match &ed.video {
            Some(v) => {
                let name: String = if v.name.chars().count() > 30 {
                    format!("{}…", v.name.chars().take(29).collect::<String>())
                } else {
                    v.name.clone()
                };
                format!(
                    "{} · {}×{} celdas · {} fotogramas · {:.0} fps",
                    name,
                    v.cols,
                    v.rows,
                    v.frames.len(),
                    v.fps
                )
            }
            None => {
                "Sin vídeo. Abre un MP4 o WebM local: se decodifica dentro de la app, sin ffmpeg."
                    .to_string()
            }
        })
    };

    let ctx_frame = ctx.clone();
    let frame_value = move || {
        let _ = ver.get();
        ctx_frame.read(|ed| ed.video_frame as i32)
    };
    let ctx_max = ctx.clone();
    let frame_max = move || {
        let _ = ver.get();
        ctx_max
            .read(|ed| ed.video_len().saturating_sub(1) as i32)
            .max(0)
    };
    let ctx_counter = ctx.clone();
    let counter = move || {
        let _ = ver.get();
        ctx_counter.read(|ed| format!("{} / {}", ed.video_frame + 1, ed.video_len().max(1)))
    };

    let loop_now = ctx.read(|ed| ed.video_loop);
    let fast_now = ctx.read(|ed| ed.video_fast);
    let speed_now = ctx.read(|ed| ed.video_speed);
    let speed_index = (speed_now * 100.0).round() as i32;

    let ctx_open = ctx.clone();
    let ctx_gif = ctx.clone();
    let ctx_seek = ctx.clone();
    let ctx_seek_end = ctx_seek.clone();
    let frame_last = Rc::new(Cell::new(0.0f64));

    let ctx_mask = ctx.clone();
    let mask_panel = move || {
        let _ = ver.get();
        let Some(index) = ctx_mask.read(|ed| ed.timeline_sel) else {
            return ().into_view();
        };
        let Some((mask, bg)) =
            ctx_mask.read(|ed| ed.clip_mask(index).map(|mask| (mask, ed.clip_bg(index))))
        else {
            return ().into_view();
        };
        let bg_index = match bg {
            None => 0,
            Some([0, 0, 0]) => 1,
            Some([255, 255, 255]) => 2,
            Some([200, 40, 40]) => 3,
            Some([40, 80, 200]) => 4,
            Some([40, 160, 90]) => 5,
            Some([110, 110, 110]) => 6,
            _ => 0,
        };
        let cx = (mask.cx * 100.0).round() as i32;
        let cy = (mask.cy * 100.0).round() as i32;
        let rx = (mask.rx * 100.0).round() as i32;
        let ry = (mask.ry * 100.0).round() as i32;
        let feather = (mask.feather * 100.0).round() as i32;
        let set_cx = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_mask(index, |m| m.cx = v as f32 / 100.0);
        };
        let set_cy = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_mask(index, |m| m.cy = v as f32 / 100.0);
        };
        let set_rx = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_mask(index, |m| m.rx = (v as f32 / 100.0).max(0.01));
        };
        let set_ry = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_mask(index, |m| m.ry = (v as f32 / 100.0).max(0.01));
        };
        let set_feather = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_mask(index, |m| m.feather = v as f32 / 100.0);
        };
        let ctx_enabled = ctx_mask.clone();
        let ctx_shape = ctx_mask.clone();
        let ctx_bg = ctx_mask.clone();
        let ctx_full = ctx_mask.clone();

        view! {
            <div class="panel-section">
                <div class="section-head">
                    <span>"Máscara y fondo"</span>
                    <span class="section-badge">
                        {if mask.enabled { "MÁSCARA" } else { "LIBRE" }}
                    </span>
                </div>
                <label class="ctl-check">
                    <input
                        type="checkbox"
                        prop:checked=mask.enabled
                        on:change=move |ev| {
                            let value = event_target_checked(&ev);
                            ctx_enabled.with(|ed| ed.clip_set_mask(index, |m| m.enabled = value));
                        }
                    />
                    <span>"Máscara activa"</span>
                </label>
                <label class="ctl ctl-select" title="Forma de la máscara">
                    <span class="ctl-label">"Forma"</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                            ctx_shape.with(|ed| {
                                ed.clip_set_mask(index, |m| {
                                    m.shape = crate::video_edit::MaskShape::from_index(v)
                                })
                            });
                        }
                    }>
                        <option value="0" selected=mask.shape.index() == 0>"Elipse"</option>
                        <option value="1" selected=mask.shape.index() == 1>"Rectángulo"</option>
                    </select>
                </label>
                <div class="ctl-grid">
                    {anim_number(&ctx_mask, "Centro X %", cx, 0, 100, set_cx)}
                    {anim_number(&ctx_mask, "Centro Y %", cy, 0, 100, set_cy)}
                    {anim_number(&ctx_mask, "Tamaño X %", rx, 5, 100, set_rx)}
                    {anim_number(&ctx_mask, "Tamaño Y %", ry, 5, 100, set_ry)}
                    {anim_number(&ctx_mask, "Suavizado %", feather, 0, 90, set_feather)}
                </div>
                <label class="ctl ctl-select" title="Fondo sólido detrás del clip">
                    <span class="ctl-label">"Fondo"</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                            let color = match v {
                                1 => Some([0, 0, 0]),
                                2 => Some([255, 255, 255]),
                                3 => Some([200, 40, 40]),
                                4 => Some([40, 80, 200]),
                                5 => Some([40, 160, 90]),
                                6 => Some([110, 110, 110]),
                                _ => None,
                            };
                            ctx_bg.with(|ed| ed.clip_set_bg(index, color));
                        }
                    }>
                        <option value="0" selected=bg_index == 0>"Sin fondo"</option>
                        <option value="1" selected=bg_index == 1>"Negro"</option>
                        <option value="2" selected=bg_index == 2>"Blanco"</option>
                        <option value="3" selected=bg_index == 3>"Rojo"</option>
                        <option value="4" selected=bg_index == 4>"Azul"</option>
                        <option value="5" selected=bg_index == 5>"Verde"</option>
                        <option value="6" selected=bg_index == 6>"Gris"</option>
                    </select>
                </label>
                <button class="btn small full" on:click=move |_| {
                    ctx_full.with(|ed| {
                        ed.clip_set_mask(index, |m| {
                            *m = crate::video_edit::ClipMask {
                                enabled: true,
                                shape: crate::video_edit::MaskShape::Ellipse,
                                cx: 0.5,
                                cy: 0.5,
                                rx: 0.35,
                                ry: 0.35,
                                feather: 0.15,
                            };
                        });
                    });
                }>"Restablecer máscara"</button>
                <div class="section-note">
                    "La máscara recorta el clip (elipse o rectángulo). Con fondo sólido, el ASCII queda solo dentro de la máscara sobre ese color."
                </div>
            </div>
        }
        .into_view()
    };
    let ctx_fx = ctx.clone();
    let effects_panel = move || {
        let _ = ver.get();
        let Some(index) = ctx_fx.read(|ed| ed.timeline_sel) else {
            return ().into_view();
        };
        let Some(effect) = ctx_fx.read(|ed| ed.clip_effect(index)) else {
            return ().into_view();
        };
        let duration = effect.duration.min(120) as i32;
        let strength = (effect.strength * 100.0).round() as i32;
        let seed = (effect.seed % 100) as i32;
        let set_duration = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_effect(index, |fx| fx.duration = v.max(1) as usize);
        };
        let set_strength = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_effect(index, |fx| fx.strength = v as f32 / 100.0);
        };
        let set_seed = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_effect(index, |fx| fx.seed = v.max(0) as u32);
        };
        let ctx_kind = ctx_fx.clone();
        let ctx_reset = ctx_fx.clone();

        view! {
            <div class="panel-section">
                <div class="section-head">
                    <span>"Efectos dinámicos"</span>
                    <span class="section-badge">
                        {if effect.is_active() { effect.kind.short() } else { "OFF" }}
                    </span>
                </div>
                <label class="ctl ctl-select" title="Efecto del clip">
                    <span class="ctl-label">"Efecto"</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                            ctx_kind.with(|ed| {
                                ed.clip_set_effect(index, |fx| {
                                    fx.kind = crate::video_edit::ClipEffectKind::from_index(v)
                                })
                            });
                        }
                    }>
                        <option value="0" selected=effect.kind.index() == 0>"Sin efecto"</option>
                        <option value="1" selected=effect.kind.index() == 1>"GrowIn (entrada)"</option>
                        <option value="2" selected=effect.kind.index() == 2>"Pulse (latido)"</option>
                        <option value="3" selected=effect.kind.index() == 3>"Dissolve (partículas)"</option>
                    </select>
                </label>
                <div class="ctl-grid">
                    {anim_number(&ctx_fx, "Duración (frames)", duration, 1, 120, set_duration)}
                    {anim_number(&ctx_fx, "Intensidad %", strength, 0, 100, set_strength)}
                    {anim_number(&ctx_fx, "Semilla", seed, 0, 99, set_seed)}
                </div>
                <button class="btn small full" on:click=move |_| {
                    ctx_reset.with(|ed| {
                        ed.clip_set_effect(index, |fx| {
                            *fx = crate::video_edit::ClipEffect::default();
                        });
                    });
                }>"Quitar efecto"</button>
                <div class="section-note">
                    "GrowIn escala desde 0 al empezar; Pulse late durante todo el clip; Dissolve materializa el ASCII con partículas al inicio. Se aplican al render, la reproducción y el GIF."
                </div>
            </div>
        }
        .into_view()
    };
    let ctx_src = ctx.clone();
    let source_panel = move || {
        let _ = ver.get();
        let Some(index) = ctx_src.read(|ed| ed.timeline_sel) else {
            return ().into_view();
        };
        let Some(source) = ctx_src.read(|ed| ed.clip_source(index)) else {
            return ().into_view();
        };
        match source {
            crate::video_edit::ClipSource::Text(text) => {
                let scale = text.scale.clamp(1, 8) as i32;
                let fg_index = color_index(Some(text.fg));
                let bg_index = color_index(text.bg);
                let ctx_text = ctx_src.clone();
                let ctx_fg = ctx_src.clone();
                let ctx_bg = ctx_src.clone();
                let ctx_scale = ctx_src.clone();
                let ctx_reset = ctx_src.clone();
                let set_scale = move |ed: &mut crate::editor::Editor, v: i32| {
                    ed.clip_set_text(index, |t| t.scale = v.clamp(1, 8) as usize);
                };
                view! {
                    <div class="panel-section">
                        <div class="section-head">
                            <span>"Capa de texto"</span>
                            <span class="section-badge">"TXT"</span>
                        </div>
                        <textarea
                            class="text-layer-input"
                            rows="3"
                            prop:value=text.text.clone()
                            on:input=move |ev| {
                                let value = event_target_value(&ev);
                                ctx_text.with(|ed| ed.clip_set_text(index, |t| t.text = value));
                            }
                        ></textarea>
                        <label class="ctl ctl-select" title="Color del texto">
                            <span class="ctl-label">"Color"</span>
                            <select on:change=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                    let color = preset_color(v).unwrap_or([255, 255, 255]);
                                    ctx_fg.with(|ed| ed.clip_set_text(index, |t| t.fg = color));
                                }
                            }>
                                <option value="1" selected=fg_index == 1>"Negro"</option>
                                <option value="2" selected=fg_index == 2>"Blanco"</option>
                                <option value="3" selected=fg_index == 3>"Rojo"</option>
                                <option value="4" selected=fg_index == 4>"Azul"</option>
                                <option value="5" selected=fg_index == 5>"Verde"</option>
                                <option value="6" selected=fg_index == 6>"Gris"</option>
                            </select>
                        </label>
                        <label class="ctl ctl-select" title="Fondo del texto">
                            <span class="ctl-label">"Fondo"</span>
                            <select on:change=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                    let color = preset_color(v);
                                    ctx_bg.with(|ed| ed.clip_set_text(index, |t| t.bg = color));
                                }
                            }>
                                <option value="0" selected=bg_index == 0>"Transparente"</option>
                                <option value="1" selected=bg_index == 1>"Negro"</option>
                                <option value="2" selected=bg_index == 2>"Blanco"</option>
                                <option value="3" selected=bg_index == 3>"Rojo"</option>
                                <option value="4" selected=bg_index == 4>"Azul"</option>
                                <option value="5" selected=bg_index == 5>"Verde"</option>
                                <option value="6" selected=bg_index == 6>"Gris"</option>
                            </select>
                        </label>
                        <div class="ctl-grid">
                            {anim_number(&ctx_scale, "Escala", scale, 1, 8, set_scale)}
                        </div>
                        <button class="btn small full" on:click=move |_| {
                            ctx_reset.with(|ed| {
                                ed.clip_set_text(index, |t| {
                                    *t = crate::video_edit::TextLayer::default();
                                });
                            });
                        }>"Restablecer texto"</button>
                        <div class="section-note">
                            "El texto se centra y se rasteriza sobre la rejilla; la escala agranda los caracteres. Arrástralo en el timeline para moverlo de pista."
                        </div>
                    </div>
                }
                .into_view()
            }
            crate::video_edit::ClipSource::Solid(color) => {
                let color_index = color_index(Some(color));
                let ctx_color = ctx_src.clone();
                view! {
                    <div class="panel-section">
                        <div class="section-head">
                            <span>"Capa sólida"</span>
                            <span class="section-badge">"SOLID"</span>
                        </div>
                        <label class="ctl ctl-select" title="Color de la capa">
                            <span class="ctl-label">"Color"</span>
                            <select on:change=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                    let color = preset_color(v).unwrap_or([0, 0, 0]);
                                    ctx_color.with(|ed| ed.clip_set_solid(index, color));
                                }
                            }>
                                <option value="1" selected=color_index == 1>"Negro"</option>
                                <option value="2" selected=color_index == 2>"Blanco"</option>
                                <option value="3" selected=color_index == 3>"Rojo"</option>
                                <option value="4" selected=color_index == 4>"Azul"</option>
                                <option value="5" selected=color_index == 5>"Verde"</option>
                                <option value="6" selected=color_index == 6>"Gris"</option>
                            </select>
                        </label>
                        <div class="section-note">
                            "Rellena el fotograma con un color plano. Combínalo con máscara, transformación y efectos como cualquier clip."
                        </div>
                    </div>
                }
                .into_view()
            }
            crate::video_edit::ClipSource::Video => ().into_view(),
        }
    };
    let ctx_tf = ctx.clone();
    let transform_panel = move || {
        let _ = ver.get();
        let Some(index) = ctx_tf.read(|ed| ed.timeline_sel) else {
            return view! {
                <div class="panel-section">
                    <div class="section-head"><span>"Transformación"</span></div>
                    <div class="section-note">
                        "Selecciona un clip en la línea de tiempo para animar su escala, rotación y shear."
                    </div>
                </div>
            }
            .into_view();
        };
        let Some((name, transform, has_key, key_count, track, tracks)) = ctx_tf.read(|ed| {
            ed.clip_transform(index).map(|transform| {
                let name = ed
                    .timeline
                    .as_ref()
                    .and_then(|timeline| timeline.clips.get(index))
                    .map(|clip| clip.name.clone())
                    .unwrap_or_default();
                let tracks = ed
                    .timeline
                    .as_ref()
                    .map(|timeline| timeline.tracks.max(1))
                    .unwrap_or(1);
                (
                    name,
                    transform,
                    ed.clip_has_transform_key(index),
                    ed.clip_transform_key_count(index),
                    ed.clip_track(index).unwrap_or(0),
                    tracks,
                )
            })
        }) else {
            return ().into_view();
        };

        let x = transform.x.round() as i32;
        let y = transform.y.round() as i32;
        let sx = (transform.scale_x * 100.0).round() as i32;
        let sy = (transform.scale_y * 100.0).round() as i32;
        let rot = transform.rot.round() as i32;
        let shear = (transform.shear * 100.0).round() as i32;
        let alpha = (transform.alpha * 255.0).round() as i32;

        let set_x = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.x = v as f32);
        };
        let set_y = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.y = v as f32);
        };
        let set_sx = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.scale_x = (v as f32 / 100.0).max(0.01));
        };
        let set_sy = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.scale_y = (v as f32 / 100.0).max(0.01));
        };
        let set_rot = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.rot = v as f32);
        };
        let set_shear = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.shear = v as f32 / 100.0);
        };
        let set_alpha = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.clip_set_transform(index, |t| t.alpha = v as f32 / 255.0);
        };
        let ctx_key = ctx_tf.clone();
        let ctx_remove = ctx_tf.clone();
        let ctx_reset = ctx_tf.clone();
        let ctx_track = ctx_tf.clone();

        view! {
            <div class="panel-section">
                <div class="section-head">
                    <span>"Transformación"</span>
                    <span class="section-badge">
                        {if has_key { format!("KEY · {key_count}") } else { format!("{key_count} keys") }}
                    </span>
                </div>
                <div class="section-note">{name}</div>
                <label class="ctl ctl-select" title="Pista del clip (las pistas superiores se dibujan encima)">
                    <span class="ctl-label">"Pista"</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                            ctx_track.with(|ed| ed.clip_set_track(index, v));
                        }
                    }>
                        {(0..tracks)
                            .map(|t| {
                                view! {
                                    <option value=t.to_string() selected=t == track>
                                        {format!("Pista {}", t + 1)}
                                    </option>
                                }
                            })
                            .collect_view()}
                    </select>
                </label>
                <div class="ctl-grid tf-grid">
                    {anim_number(&ctx_tf, "X", x, -200, 200, set_x)}
                    {anim_number(&ctx_tf, "Y", y, -200, 200, set_y)}
                    {anim_number(&ctx_tf, "Escala X %", sx, 5, 300, set_sx)}
                    {anim_number(&ctx_tf, "Escala Y %", sy, 5, 300, set_sy)}
                    {anim_number(&ctx_tf, "Rotación", rot, -180, 180, set_rot)}
                    {anim_number(&ctx_tf, "Shear %", shear, -150, 150, set_shear)}
                    {anim_number(&ctx_tf, "Alfa", alpha, 0, 255, set_alpha)}
                </div>
                <div class="export-grid">
                    <button class="btn small" title="Fija un keyframe en el playhead" on:click=move |_| {
                        ctx_key.with(|ed| ed.clip_add_transform_key(index));
                    }>{icon("keyframe")}" Fijar key"</button>
                    <button class="btn small" title="Elimina el keyframe del playhead" on:click=move |_| {
                        ctx_remove.with(|ed| ed.clip_remove_transform_key(index));
                    }>{icon("trash")}" Quitar key"</button>
                </div>
                <button class="btn small full" on:click=move |_| {
                    ctx_reset.with(|ed| {
                        ed.clip_set_transform(index, |t| *t = crate::scene::Transform::default());
                    });
                }>"Restablecer transformación"</button>
                <div class="section-note">
                    "Mueve el playhead y cambia los valores para animar. Escala X al 20% aplasta el clip; shear inclina."
                </div>
            </div>
        }
        .into_view()
    };

    view! {
        <div class="panel-content">
            <div class="panel-section">
                <div class="section-head"><span>"Vídeo"</span></div>
                <button class="btn primary full" on:click=move |_| actions::exec(&ctx_open, Command::OpenVideo)>
                    {icon("film")}
                    <span>"Abrir vídeo…"</span>
                </button>
                <div class="section-note">{info}</div>
                <div class="section-note">
                    "Hasta 300 fotogramas. Ajusta columnas, rampa y color antes de abrir el vídeo. La captura rápida usa modo tono; desactívala para shape-match detallado."
                </div>
                {check_box(&ctx, "Captura rápida (tono)", fast_now, |ed, v| ed.video_fast = v)}
            </div>
            <div class="panel-section">
                <div class="section-head"><span>"Reproducción"</span></div>
                <div class="section-note">
                    "Usa Espacio o los botones de la barra del timeline para reproducir, pausar y detener."
                </div>
                <label class="ctl ctl-slider" title="Fotograma">
                    <span class="ctl-label">"Fotograma"</span>
                    <input
                        type="range"
                        min="0"
                        max=move || frame_max().to_string()
                        prop:value=move || frame_value().to_string()
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                                let now = js_sys::Date::now();
                                if now - frame_last.get() >= 40.0 {
                                    frame_last.set(now);
                                    ctx_seek.with_silent(|ed| {
                                        ed.pause_video();
                                        ed.apply_video_frame(v);
                                    });
                                }
                            }
                        }
                        on:change=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                                ctx_seek_end.with(|ed| {
                                    ed.pause_video();
                                    ed.apply_video_frame(v);
                                });
                            }
                        }
                    />
                    <span class="ctl-value">{counter}</span>
                </label>
                {check_box(&ctx, "Bucle", loop_now, |ed, v| ed.video_loop = v)}
                {select_field(
                    &ctx,
                    "Velocidad",
                    vec![("0.5×", 50), ("1×", 100), ("1.5×", 150), ("2×", 200)],
                    speed_index,
                    |ed, v| ed.video_speed = v as f32 / 100.0,
                )}
            </div>
            {source_panel}
            {transform_panel}
            {mask_panel}
            {effects_panel}
            <div class="panel-section">
                <div class="section-head"><span>"Exportar"</span></div>
                <button class="btn primary full" on:click=move |_| actions::exec(&ctx_gif, Command::VideoExportGif)>
                    {icon("download")}
                    <span>"GIF animado"</span>
                </button>
                <div class="section-note">
                    "El GIF usa todos los fotogramas capturados. PNG, TXT, HTML, SVG y ANSI exportan el fotograma actual."
                </div>
            </div>
        </div>
    }
}

#[component]
fn ExportPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_scale = ctx.clone();
    let current_scale = ctx_scale.read(|ed| ed.export_scale);
    let ctx_info = ctx.clone();
    let info = move || {
        let _ = ver.get();
        ctx_info.read(|ed| {
            let w = ed.doc.width as u32 * crate::engine::GW as u32 * ed.export_scale;
            let h = ed.doc.height as u32 * crate::engine::GH as u32 * ed.export_scale;
            format!("{w} × {h} px · {:.1} MP", w as f32 * h as f32 / 1_000_000.0)
        })
    };

    view! {
        <div class="panel-content">
            <div class="panel-section">
                <div class="section-head"><span>"Imagen"</span></div>
                <label class="ctl ctl-select">
                    <span class="ctl-label">Escala</span>
                    <select on:change={
                        let ctx_scale = ctx_scale.clone();
                        move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<u32>() {
                                ctx_scale.with(|ed| ed.export_scale = v.clamp(1, 6));
                            }
                        }
                    }>
                        {[1u32, 2, 3, 4, 6].into_iter().map(|s| {
                            let selected = current_scale == s;
                            view! { <option value=s.to_string() selected=selected>{format!("{s}x")}</option> }
                        }).collect_view()}
                    </select>
                </label>
                {check_box(&ctx, "Fondo transparente", ctx.read(|ed| ed.export_transparent), |ed, v| ed.export_transparent = v)}
                <div class="section-note">{info}</div>
                <button class="btn primary full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::ExportPng)
                }>
                    {icon("download")}
                    <span>"Exportar PNG"</span>
                </button>
            </div>
            <div class="panel-section">
                <div class="section-head"><span>"Formatos"</span></div>
                <div class="export-grid">
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportTxt)
                    }>{icon("file")}<span>"TXT"</span></button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportHtml)
                    }>{icon("globe")}<span>"HTML"</span></button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportSvg)
                    }>{icon("vector")}<span>"SVG"</span></button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportAnsi)
                    }>{icon("terminal")}<span>"ANSI"</span></button>
                </div>
                <button class="btn small full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::CopyAscii)
                }>{icon("copy")}<span>"Copiar ASCII"</span></button>
                <button class="btn small full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::SaveProject)
                }>{icon("save")}<span>"Guardar proyecto .ascs.json"</span></button>
            </div>
            <div class="panel-section">
                <div class="section-head"><span>"Consejos"</span></div>
                <div class="section-note">
                    "Para GitHub usa 80–120 columnas. Para terminal, desactiva el fondo y exporta ANSI. El PNG se genera a 8×12 px por celda."
                </div>
            </div>
        </div>
    }
}

fn preset_color(index: i32) -> Option<crate::model::Rgb> {
    match index {
        1 => Some([0, 0, 0]),
        2 => Some([255, 255, 255]),
        3 => Some([200, 40, 40]),
        4 => Some([40, 80, 200]),
        5 => Some([40, 160, 90]),
        6 => Some([110, 110, 110]),
        _ => None,
    }
}

fn color_index(color: Option<crate::model::Rgb>) -> i32 {
    match color {
        None => 0,
        Some([0, 0, 0]) => 1,
        Some([255, 255, 255]) => 2,
        Some([200, 40, 40]) => 3,
        Some([40, 80, 200]) => 4,
        Some([40, 160, 90]) => 5,
        Some([110, 110, 110]) => 6,
        Some(_) => 0,
    }
}

fn anim_number(
    ctx: &Ctx,
    label: &'static str,
    value: i32,
    min: i32,
    max: i32,
    set: impl Fn(&mut crate::editor::Editor, i32) + 'static,
) -> View {
    let set = std::rc::Rc::new(set);
    let ctx_input = ctx.clone();
    let set_input = set.clone();
    let ctx_minus = ctx.clone();
    let set_minus = set.clone();
    let ctx_plus = ctx.clone();
    let set_plus = set;
    let current = value;
    view! {
        <label class="ctl ctl-num" title=label>
            <span class="ctl-label">{label}</span>
            <button
                class="num-step"
                title="Restar"
                on:click=move |_| {
                    let next = (current - 1).clamp(min, max);
                    ctx_minus.with(|ed| set_minus(ed, next));
                }
            >"−"</button>
            <input
                type="number"
                min=min.to_string()
                max=max.to_string()
                prop:value=value.to_string()
                on:change=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        let v = v.clamp(min, max);
                        ctx_input.with(|ed| set_input(ed, v));
                    }
                }
            />
            <button
                class="num-step"
                title="Sumar"
                on:click=move |_| {
                    let next = (current + 1).clamp(min, max);
                    ctx_plus.with(|ed| set_plus(ed, next));
                }
            >"+"</button>
        </label>
    }
    .into_view()
}

#[component]
fn AnimPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let ctx_new = ctx.clone();
    let ctx_demo = ctx.clone();
    let ctx_doc = ctx.clone();
    let ctx_info = ctx.clone();
    let info = move || {
        let _ = ver.get();
        ctx_info.read(|ed| match &ed.anim {
            None => {
                "Sin proyecto. Crea uno nuevo o convierte la imagen actual en objeto.".to_string()
            }
            Some(a) => format!(
                "{} objetos · {} fotogramas · {:.0} fps",
                a.objects.len(),
                a.len(),
                a.fps
            ),
        })
    };

    let ctx_show = ctx.clone();
    let anim_open = create_memo(move |_| {
        let _ = ver.get();
        ctx_show.read(|ed| ed.anim.is_some())
    });
    let editor = move || {
        if anim_open.get() {
            view! { <AnimEditor/> }.into_view()
        } else {
            ().into_view()
        }
    };

    view! {
        <div class="panel-content">
            <div class="panel-section">
                <div class="section-head"><span>"Proyecto de animación"</span></div>
                <div class="export-grid">
                    <button class="btn primary small" on:click=move |_| actions::exec(&ctx_new, Command::AnimStart)>
                        {icon("film")}
                        <span>"Nuevo"</span>
                    </button>
                    <button class="btn small" title="Convierte la imagen actual en un objeto" on:click=move |_| actions::exec(&ctx_doc, Command::AnimFromDocument)>
                        {icon("image")}
                        <span>"Usar imagen"</span>
                    </button>
                    <button class="btn small" title="Escena de ejemplo con varios assets" on:click=move |_| actions::exec(&ctx_demo, Command::AnimDemo)>
                        {icon("sparkles")}
                        <span>"Demo"</span>
                    </button>
                </div>
                <div class="section-note">{info}</div>
            </div>
            {editor}
        </div>
    }
}

#[component]
fn AnimEditor() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let ctx_max = ctx.clone();
    let frame_max = move || {
        let _ = ver.get();
        ctx_max
            .read(|ed| ed.anim_len().saturating_sub(1) as i32)
            .max(0)
    };
    let ctx_counter = ctx.clone();
    let counter = move || {
        let _ = ver.get();
        ctx_counter.read(|ed| format!("{} / {}", ed.anim_frame + 1, ed.anim_len().max(1)))
    };
    let ctx_value = ctx.clone();
    let frame_value = move || {
        let _ = ver.get();
        ctx_value.read(|ed| ed.anim_frame)
    };
    let loop_now = ctx.read(|ed| ed.anim_loop);
    let onion_now = ctx.read(|ed| ed.view.onion);
    let speed_index = (ctx.read(|ed| ed.anim_speed) * 100.0).round() as i32;
    let fps_now = ctx.read(|ed| ed.anim.as_ref().map(|a| a.fps.round() as i32).unwrap_or(10));
    let frames_now = ctx.read(|ed| ed.anim_len() as i32);

    let ctx_seek = ctx.clone();
    let ctx_seek_end = ctx_seek.clone();
    let frame_last = Rc::new(Cell::new(0.0f64));

    let ctx_rows = ctx.clone();
    let rows = move || {
        let _ = ver.get();
        let (objects, selected) = ctx_rows.read(|ed| {
            (
                ed.anim
                    .as_ref()
                    .map(|a| {
                        a.objects
                            .iter()
                            .map(|o| (o.name.clone(), o.visible))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default(),
                ed.anim_sel_obj,
            )
        });
        objects
            .into_iter()
            .enumerate()
            .map(|(index, (name, visible))| {
                let label = name.clone();
                let ctx_sel = ctx_rows.clone();
                let ctx_eye = ctx_rows.clone();
                let ctx_up = ctx_rows.clone();
                let ctx_down = ctx_rows.clone();
                let ctx_dup = ctx_rows.clone();
                let ctx_del = ctx_rows.clone();
                view! {
                    <div class="obj-row" class:active=selected == Some(index)>
                        <button
                            class="obj-name"
                            title="Seleccionar objeto"
                            on:click=move |_| {
                                ctx_sel.with(|ed| {
                                    ed.anim_sel_obj = Some(index);
                                    ed.status = format!("Objeto: {name}");
                                });
                            }
                        >
                            {label.clone()}
                        </button>
                        <button
                            class="mini-btn"
                            title="Visibilidad"
                            on:click=move |_| {
                                ctx_eye.with(|ed| {
                                    if let Some(o) = ed.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                                        o.visible = !o.visible;
                                    }
                                    let frame = ed.anim_frame;
                                    ed.apply_anim_frame(frame);
                                });
                            }
                        >
                            {if visible { icon("eye") } else { icon("eye-off") }}
                        </button>
                        <button class="mini-btn" title="Subir" on:click=move |_| {
                            ctx_up.with(|ed| ed.anim_reorder_object(index, 1));
                        }>{icon("up")}</button>
                        <button class="mini-btn" title="Bajar" on:click=move |_| {
                            ctx_down.with(|ed| ed.anim_reorder_object(index, -1));
                        }>{icon("down")}</button>
                        <button class="mini-btn" title="Duplicar" on:click=move |_| {
                            ctx_dup.with(|ed| ed.anim_duplicate_object(index));
                        }>{icon("duplicate")}</button>
                        <button class="mini-btn" title="Eliminar" on:click=move |_| {
                            ctx_del.with(|ed| ed.anim_delete_object(index));
                        }>{icon("trash")}</button>
                    </div>
                }
            })
            .collect_view()
    };

    let ctx_obj_ctrl = ctx.clone();
    let object_controls = move || {
        let _ = ver.get();
        let Some(index) = ctx_obj_ctrl.read(|ed| ed.anim_sel_obj) else {
            return ().into_view();
        };
        let data = ctx_obj_ctrl.read(|ed| {
            ed.anim
                .as_ref()
                .and_then(|a| a.objects.get(index))
                .map(|o| {
                    let frame = ed.anim_frame;
                    let key = o.sample(frame);
                    (
                        key.x,
                        key.y,
                        key.rot,
                        key.alpha,
                        o.glyph.mode.index(),
                        o.glyph.variants.iter().collect::<String>(),
                        (o.glyph.speed * 10.0).round() as i32,
                        o.has_key_at(frame),
                        o.keys.len(),
                    )
                })
        });
        let Some((x, y, rot, alpha, mode, variants, speed, has_key, key_count)) = data else {
            return ().into_view();
        };

        let x_set = move |ed: &mut crate::editor::Editor, v: i32| {
            let frame = ed.anim_frame;
            let y = ed
                .anim
                .as_ref()
                .and_then(|a| a.objects.get(index))
                .map(|o| o.sample(frame).y)
                .unwrap_or(0);
            ed.anim_set_object_pos(index, v, y);
        };
        let y_set = move |ed: &mut crate::editor::Editor, v: i32| {
            let frame = ed.anim_frame;
            let x = ed
                .anim
                .as_ref()
                .and_then(|a| a.objects.get(index))
                .map(|o| o.sample(frame).x)
                .unwrap_or(0);
            ed.anim_set_object_pos(index, x, v);
        };
        let rot_set = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.anim_modify_key(index, |key| key.rot = v);
        };
        let alpha_set = move |ed: &mut crate::editor::Editor, v: i32| {
            ed.anim_modify_key(index, |key| key.alpha = v.clamp(0, 255) as u8);
        };

        let ctx_mode = ctx_obj_ctrl.clone();
        let ctx_variants = ctx_obj_ctrl.clone();
        let ctx_key = ctx_obj_ctrl.clone();
        let ctx_remove_key = ctx_obj_ctrl.clone();
        let ctx_vary = ctx_obj_ctrl.clone();

        view! {
            <div class="panel-section">
                <div class="section-head">
                    <span>"Objeto"</span>
                    <span class="section-badge">
                        {if has_key { format!("KEY · {key_count}") } else { format!("{key_count} keys") }}
                    </span>
                </div>
                <div class="ctl-grid">
                    {anim_number(&ctx_obj_ctrl, "X", x, -400, 400, x_set)}
                    {anim_number(&ctx_obj_ctrl, "Y", y, -400, 400, y_set)}
                    {anim_number(&ctx_obj_ctrl, "Giro", rot, -4, 4, rot_set)}
                    {anim_number(&ctx_obj_ctrl, "Alfa", alpha as i32, 0, 255, alpha_set)}
                </div>
                <label class="ctl ctl-select" title="Animación de glifos">
                    <span class="ctl-label">"Glifos"</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                            ctx_mode.with(|ed| {
                                if let Some(o) = ed.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                                    o.glyph.mode = crate::anim::GlyphMode::ALL
                                        .get(v.clamp(0, 5) as usize)
                                        .copied()
                                        .unwrap_or(crate::anim::GlyphMode::Static);
                                }
                                let frame = ed.anim_frame;
                                ed.apply_anim_frame(frame);
                            });
                        }
                    }>
                        {crate::anim::GlyphMode::ALL.into_iter().enumerate().map(|(i, m)| view! {
                            <option value=i.to_string() selected=i as i32 == mode>{m.label()}</option>
                        }).collect_view()}
                    </select>
                </label>
                <label class="ctl ctl-text wide" title="Variantes de glifo">
                    <span class="ctl-label">"Variantes"</span>
                    <input
                        type="text"
                        prop:value=variants
                        on:change=move |ev| {
                            let text = event_target_value(&ev);
                            ctx_variants.with(|ed| {
                                if let Some(o) = ed.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                                    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
                                    if !chars.is_empty() {
                                        o.glyph.variants = chars;
                                    }
                                }
                                let frame = ed.anim_frame;
                                ed.apply_anim_frame(frame);
                            });
                        }
                    />
                </label>
                {anim_number(&ctx_obj_ctrl, "Velocidad ×10", speed, 0, 60, {
                    move |ed: &mut crate::editor::Editor, v: i32| {
                        if let Some(o) = ed.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                            o.glyph.speed = v as f32 / 10.0;
                        }
                        let frame = ed.anim_frame;
                        ed.apply_anim_frame(frame);
                    }
                })}
                <div class="export-grid">
                    <button class="btn small" title="Fija un keyframe en el fotograma actual" on:click=move |_| {
                        ctx_key.with(|ed| ed.anim_modify_key(index, |_| {}));
                    }>{icon("keyframe")}" Fijar key"</button>
                    <button class="btn small" title="Elimina el keyframe del fotograma actual" on:click=move |_| {
                        let removed = ctx_remove_key.ed.borrow_mut().anim_remove_key(index);
                        ctx_remove_key.with(|ed| {
                            ed.status = if removed {
                                "Keyframe eliminado".into()
                            } else {
                                "No hay keyframe en este fotograma".into()
                            };
                        });
                    }>{icon("trash")}" Quitar key"</button>
                </div>
                <button
                    class="btn small full"
                    title="Genera una variación aleatoria de la animación de glifos"
                    on:click=move |_| {
                        ctx_vary.with(|ed| {
                            ed.anim_record("Variar glifos");
                            if let Some(o) = ed.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                                o.glyph.seed = (js_sys::Math::random() * 1_000_000.0) as u32;
                                o.glyph.speed = 0.4 + (js_sys::Math::random() as f32) * 1.8;
                            }
                            let frame = ed.anim_frame;
                            ed.apply_anim_frame(frame);
                        });
                    }
                >
                    {icon("sparkles")}
                    <span>"Variar esta animación"</span>
                </button>
                <div class="section-note">
                    "Cambia X/Y en distintos fotogramas para animar el movimiento. El giro rota los glifos 90° por paso."
                </div>
            </div>
        }
        .into_view()
    };

    let ctx_assets = ctx.clone();
    let assets = move || {
        let _ = ver.get();
        let list: Vec<(usize, String)> = ctx_assets.read(|ed| {
            ed.anim_assets
                .iter()
                .enumerate()
                .map(|(i, a)| (i, a.name.clone()))
                .collect()
        });
        list.into_iter()
            .map(|(index, name)| {
                let ctx_add = ctx_assets.clone();
                view! {
                    <button class="btn small" title="Añadir a la animación" on:click=move |_| {
                        actions::exec(&ctx_add, Command::AnimAsset(index));
                    }>{name}</button>
                }
            })
            .collect_view()
    };

    let ctx_gif = ctx.clone();
    let ctx_webm = ctx.clone();
    let ctx_exit = ctx.clone();
    let ctx_export_state = ctx.clone();
    let ctx_export_state2 = ctx.clone();
    let ctx_from_sel = ctx.clone();
    let ctx_dup = ctx.clone();
    let ctx_del = ctx.clone();

    view! {
        <div class="panel-section">
            <div class="section-head"><span>"Reproducción"</span></div>
            <div class="section-note">
                "Usa Espacio o los botones de la barra del timeline para reproducir, pausar y detener."
            </div>
            <label class="ctl ctl-slider" title="Fotograma">
                <span class="ctl-label">"Frame"</span>
                <input
                    type="range"
                    min="0"
                    max=move || frame_max().to_string()
                    prop:value=move || frame_value().to_string()
                    on:input=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                            let now = js_sys::Date::now();
                            if now - frame_last.get() >= 40.0 {
                                frame_last.set(now);
                                ctx_seek.with_silent(|ed| {
                                    ed.pause_anim();
                                    ed.apply_anim_frame(v);
                                });
                            }
                        }
                    }
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                            ctx_seek_end.with(|ed| {
                                ed.pause_anim();
                                ed.apply_anim_frame(v);
                            });
                        }
                    }
                />
                <span class="ctl-value">{counter}</span>
            </label>
            <div class="ctl-grid">
                {anim_number(&ctx, "FPS", fps_now, 1, 60, |ed, v| {
                    if let Some(a) = ed.anim.as_mut() {
                        a.fps = v as f64;
                    }
                })}
                {anim_number(&ctx, "Frames", frames_now, 1, 600, |ed, v| {
                    if let Some(a) = ed.anim.as_mut() {
                        a.frames = v as usize;
                    }
                    let frame = ed.anim_frame.min(ed.anim_len().saturating_sub(1));
                    ed.apply_anim_frame(frame);
                })}
            </div>
            {check_box(&ctx, "Bucle", loop_now, |ed, v| ed.anim_loop = v)}
            {check_box(&ctx, "Onion skin", onion_now, |ed, v| ed.view.onion = v)}
            {select_field(
                &ctx,
                "Velocidad",
                vec![("0.5×", 50), ("1×", 100), ("1.5×", 150), ("2×", 200)],
                speed_index,
                |ed, v| ed.anim_speed = v as f32 / 100.0,
            )}
        </div>

        <div class="panel-section">
            <div class="section-head"><span>"Objetos"</span></div>
            <div class="export-grid">
                <button class="btn small" title="Crea un objeto con la selección actual" on:click=move |_| {
                    actions::exec(&ctx_from_sel, Command::AnimFromSelection);
                }>{icon("object")}" Desde selección"</button>
            </div>
            <div class="obj-list">{rows}</div>
            <div class="export-grid">
                <button class="btn small" on:click=move |_| actions::exec(&ctx_dup, Command::AnimDuplicateObject)>
                    {icon("duplicate")}" Duplicar"</button>
                <button class="btn small" on:click=move |_| actions::exec(&ctx_del, Command::AnimDeleteObject)>
                    {icon("trash")}" Borrar"</button>
            </div>
            {object_controls}
            <AnimTimeline/>
        </div>

        <div class="panel-section">
            <div class="section-head"><span>"Assets integrados"</span></div>
            <div class="asset-grid">{assets}</div>
            <div class="section-note">
                "Cada asset trae su animación de glifos. Insértalo y ajusta posición, giro y velocidad."
            </div>
        </div>

        <div class="panel-section">
            <div class="section-head"><span>"Exportar"</span></div>
            <button
                class="btn primary full"
                prop:disabled=move || {
                    let _ = ver.get();
                    ctx_export_state.read(|ed| ed.anim.as_ref().is_none_or(|a| a.objects.is_empty()))
                }
                title="Exporta todos los fotogramas como GIF animado"
                on:click=move |_| actions::exec(&ctx_gif, Command::AnimExportGif)
            >
                {icon("download")}
                <span>"GIF animado"</span>
            </button>
            <button
                class="btn full"
                prop:disabled=move || {
                    let _ = ver.get();
                    ctx_export_state2.read(|ed| ed.anim.as_ref().is_none_or(|a| a.objects.is_empty()))
                }
                title="Graba la animación en WebM (tiempo real, sin ffmpeg)"
                on:click=move |_| actions::exec(&ctx_webm, Command::AnimExportWebm)
            >
                {icon("film")}
                <span>"Vídeo WebM"</span>
            </button>
            <div class="section-note">
                "El WebM se graba en tiempo real desde el canvas; dura lo que tardes en reproducir la animación."
            </div>
            <button class="btn full" on:click=move |_| actions::exec(&ctx_exit, Command::AnimExit)>
                <span>"Cerrar animación"</span>
            </button>
        </div>
    }
}

#[component]
fn AnimTimeline() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_data = ctx.clone();
    let body = move || {
        let _ = ver.get();
        let Some(index) = ctx_data.read(|ed| ed.anim_sel_obj) else {
            return view! {
                <div class="section-head"><span>"Timeline"</span></div>
                <div class="empty-note">
                    "Selecciona un objeto de la lista para ver y arrastrar sus keyframes."
                </div>
            }
            .into_view();
        };
        let data = ctx_data.read(|ed| {
            ed.anim
                .as_ref()
                .and_then(|a| a.objects.get(index))
                .map(|o| {
                    (
                        o.name.clone(),
                        o.keys.iter().map(|k| k.frame).collect::<Vec<_>>(),
                        ed.anim_len(),
                        ed.anim_frame,
                    )
                })
        });
        let Some((name, keys, len, current)) = data else {
            return ().into_view();
        };
        let last = len.saturating_sub(1);
        let span = last.max(1) as f32;
        let mid = last / 2;
        let ctx_seek = ctx_data.clone();
        let ctx_keys = ctx_data.clone();
        let keys_view = keys
            .iter()
            .enumerate()
            .map(|(key_index, frame)| {
                let percent = (*frame as f32 / span * 100.0).clamp(0.0, 100.0);
                let ctx_drag = ctx_keys.clone();
                view! {
                    <button
                        class="tl-key"
                        class:current=*frame == current
                        style=format!("left:calc({percent}% - 5px)")
                        title=format!("Keyframe {frame} · arrastra para mover")
                        on:pointerdown=move |ev| {
                            ev.prevent_default();
                            ev.stop_propagation();
                            let rect = web_sys::window()
                                .and_then(|window| window.document())
                                .and_then(|document| document.query_selector(".tl-track").ok().flatten())
                                .map(|element| element.get_bounding_client_rect());
                            if let Some(rect) = rect {
                                ctx_drag.with(|ed| {
                                    ed.start_timeline_drag(
                                        index,
                                        key_index,
                                        rect.left() as f32,
                                        rect.width() as f32,
                                    );
                                });
                            }
                        }
                    />
                }
            })
            .collect_view();
        let playhead = current as f32 / span * 100.0;
        view! {
            <div class="section-head">
                <span>"Timeline"</span>
                <span class="section-badge">{name}</span>
            </div>
            <div class="tl-ticks">
                <span>"0"</span>
                <span>{mid.to_string()}</span>
                <span>{last.to_string()}</span>
            </div>
            <div
                class="tl-track"
                title="Clic para ir a un fotograma"
                on:pointerdown=move |ev| {
                    if let Some(element) =
                        ev.current_target().and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    {
                        let rect = element.get_bounding_client_rect();
                        ctx_seek.with(|ed| {
                            ed.seek_timeline(
                                ev.client_x() as f32,
                                rect.left() as f32,
                                rect.width() as f32,
                            );
                        });
                    }
                }
            >
                <div class="tl-line"></div>
                {keys_view}
                <div class="tl-playhead" style=format!("left:{playhead}%")></div>
            </div>
            <div class="section-note">
                "Arrastra los diamantes para mover keyframes. Clic en la pista para saltar de fotograma."
            </div>
        }
        .into_view()
    };
    view! { <div class="timeline-block">{body}</div> }
}
