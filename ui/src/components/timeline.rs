//! Línea de tiempo de vídeo: barra estable, tira de clips y un inspector de
//! clip anclado a la barra (estilo CapCut) con las pestañas Clip, Máscara,
//! Efecto, Contenido y Reproducción.
//!
//! La barra de herramientas se crea una sola vez: los cambios de fotograma y
//! de estado no reconstruyen sus botones ni cierran los desplegables.

use leptos::*;

use crate::actions::{self, Command};
use crate::components::icon;
use crate::editor::{Ctx, Editor, TimelineUiDrag, TimelineUiDragKind};
use crate::video_edit::{ClipEffect, ClipEffectKind, ClipMask, ClipSource, MaskShape};

fn strip_rect() -> Option<web_sys::DomRect> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.query_selector(".tl-strip").ok().flatten())
        .map(|element| element.get_bounding_client_rect())
}

#[derive(Clone, PartialEq)]
struct ClipSummary {
    name: String,
    start: usize,
    length: usize,
    source_in: usize,
    track: usize,
    key_frames: Vec<usize>,
    effect: String,
    source_kind: String,
}

#[derive(Clone, PartialEq)]
struct StripData {
    clips: Vec<ClipSummary>,
    len: usize,
    zoom: f32,
    selected: Option<usize>,
    tracks: usize,
}

fn note(text: &'static str) -> View {
    view! { <div class="section-note">{text}</div> }.into_view()
}

fn menu_title(menu: &str) -> &'static str {
    match menu {
        "clip" => "Clip · transformación y pista",
        "mask" => "Máscara y fondo",
        "fx" => "Efecto dinámico",
        "source" => "Contenido del clip",
        "play" => "Reproducción",
        _ => "",
    }
}

fn menu_button(
    open: RwSignal<Option<&'static str>>,
    key: &'static str,
    label: &'static str,
) -> View {
    view! {
        <button
            class="tl-insp-btn"
            class:active=move || open.get() == Some(key)
            on:click=move |_| {
                let next = if open.get_untracked() == Some(key) {
                    None
                } else {
                    Some(key)
                };
                open.set(next);
            }
        >
            {label}
        </button>
    }
    .into_view()
}

fn num_field(
    ctx: &Ctx,
    label: &'static str,
    value: i32,
    min: i32,
    max: i32,
    set: impl Fn(&mut Editor, i32) + 'static,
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

fn clip_inspector(ctx: &Ctx, index: usize) -> View {
    let Some((name, transform, has_key, key_count, track, tracks)) = ctx.read(|ed| {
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
        return note(
            "Selecciona un clip en la línea de tiempo para animar su escala, rotación y shear.",
        );
    };

    let x = transform.x.round() as i32;
    let y = transform.y.round() as i32;
    let sx = (transform.scale_x * 100.0).round() as i32;
    let sy = (transform.scale_y * 100.0).round() as i32;
    let rot = transform.rot.round() as i32;
    let shear = (transform.shear * 100.0).round() as i32;
    let alpha = (transform.alpha * 255.0).round() as i32;

    let set_x = move |ed: &mut Editor, v: i32| ed.clip_set_transform(index, |t| t.x = v as f32);
    let set_y = move |ed: &mut Editor, v: i32| ed.clip_set_transform(index, |t| t.y = v as f32);
    let set_sx = move |ed: &mut Editor, v: i32| {
        ed.clip_set_transform(index, |t| t.scale_x = (v as f32 / 100.0).max(0.01))
    };
    let set_sy = move |ed: &mut Editor, v: i32| {
        ed.clip_set_transform(index, |t| t.scale_y = (v as f32 / 100.0).max(0.01))
    };
    let set_rot = move |ed: &mut Editor, v: i32| ed.clip_set_transform(index, |t| t.rot = v as f32);
    let set_shear =
        move |ed: &mut Editor, v: i32| ed.clip_set_transform(index, |t| t.shear = v as f32 / 100.0);
    let set_alpha =
        move |ed: &mut Editor, v: i32| ed.clip_set_transform(index, |t| t.alpha = v as f32 / 255.0);

    let ctx_key = ctx.clone();
    let ctx_remove = ctx.clone();
    let ctx_reset = ctx.clone();
    let ctx_track = ctx.clone();

    view! {
        <div class="tl-insp-row">
            <span class="section-badge">{if has_key { format!("KEY · {key_count}") } else { format!("{key_count} keys") }}</span>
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
                {num_field(ctx, "X", x, -200, 200, set_x)}
                {num_field(ctx, "Y", y, -200, 200, set_y)}
                {num_field(ctx, "Escala X %", sx, 5, 300, set_sx)}
                {num_field(ctx, "Escala Y %", sy, 5, 300, set_sy)}
                {num_field(ctx, "Rotación", rot, -180, 180, set_rot)}
                {num_field(ctx, "Shear %", shear, -150, 150, set_shear)}
                {num_field(ctx, "Alfa", alpha, 0, 255, set_alpha)}
            </div>
            <div class="export-grid">
                <button class="btn small" title="Fija un keyframe en el playhead" on:click=move |_| {
                    ctx_key.with(|ed| ed.clip_add_transform_key(index));
                }>{icon("keyframe")}" Fijar key"</button>
                <button class="btn small" title="Elimina el keyframe del playhead" on:click=move |_| {
                    ctx_remove.with(|ed| ed.clip_remove_transform_key(index));
                }>{icon("trash")}" Quitar key"</button>
                <button class="btn small" on:click=move |_| {
                    ctx_reset.with(|ed| {
                        ed.clip_set_transform(index, |t| *t = crate::scene::Transform::default());
                    });
                }>"Restablecer"</button>
            </div>
            <div class="section-note">
                {format!("{name} · mueve el playhead y cambia los valores para animar. Escala X al 20% aplasta el clip; shear inclina.")}
            </div>
        </div>
    }
    .into_view()
}

fn mask_inspector(ctx: &Ctx, index: usize) -> View {
    let Some((mask, bg)) = ctx.read(|ed| ed.clip_mask(index).map(|mask| (mask, ed.clip_bg(index))))
    else {
        return note("Selecciona un clip para aplicar una máscara o un fondo sólido.");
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
    let set_cx =
        move |ed: &mut Editor, v: i32| ed.clip_set_mask(index, |m| m.cx = v as f32 / 100.0);
    let set_cy =
        move |ed: &mut Editor, v: i32| ed.clip_set_mask(index, |m| m.cy = v as f32 / 100.0);
    let set_rx = move |ed: &mut Editor, v: i32| {
        ed.clip_set_mask(index, |m| m.rx = (v as f32 / 100.0).max(0.01))
    };
    let set_ry = move |ed: &mut Editor, v: i32| {
        ed.clip_set_mask(index, |m| m.ry = (v as f32 / 100.0).max(0.01))
    };
    let set_feather =
        move |ed: &mut Editor, v: i32| ed.clip_set_mask(index, |m| m.feather = v as f32 / 100.0);
    let ctx_enabled = ctx.clone();
    let ctx_shape = ctx.clone();
    let ctx_bg = ctx.clone();
    let ctx_full = ctx.clone();

    view! {
        <div class="tl-insp-row">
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
                            ed.clip_set_mask(index, |m| m.shape = MaskShape::from_index(v))
                        });
                    }
                }>
                    <option value="0" selected=mask.shape.index() == 0>"Elipse"</option>
                    <option value="1" selected=mask.shape.index() == 1>"Rectángulo"</option>
                </select>
            </label>
            <div class="ctl-grid">
                {num_field(ctx, "Centro X %", cx, 0, 100, set_cx)}
                {num_field(ctx, "Centro Y %", cy, 0, 100, set_cy)}
                {num_field(ctx, "Tamaño X %", rx, 5, 100, set_rx)}
                {num_field(ctx, "Tamaño Y %", ry, 5, 100, set_ry)}
                {num_field(ctx, "Suavizado %", feather, 0, 90, set_feather)}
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
            <button class="btn small" on:click=move |_| {
                ctx_full.with(|ed| {
                    ed.clip_set_mask(index, |m| {
                        *m = ClipMask {
                            enabled: true,
                            shape: MaskShape::Ellipse,
                            cx: 0.5,
                            cy: 0.5,
                            rx: 0.35,
                            ry: 0.35,
                            feather: 0.15,
                        };
                    });
                });
            }>"Restablecer máscara"</button>
            <span class="section-note">
                "La máscara recorta el clip (elipse o rectángulo). Con fondo sólido, el ASCII queda solo dentro de la máscara sobre ese color."
            </span>
        </div>
    }
    .into_view()
}

fn fx_inspector(ctx: &Ctx, index: usize) -> View {
    let Some(effect) = ctx.read(|ed| ed.clip_effect(index)) else {
        return note("Selecciona un clip para animar su entrada, pulso o partículas.");
    };
    let duration = effect.duration.min(120) as i32;
    let strength = (effect.strength * 100.0).round() as i32;
    let seed = (effect.seed % 100) as i32;
    let set_duration = move |ed: &mut Editor, v: i32| {
        ed.clip_set_effect(index, |fx| fx.duration = v.max(1) as usize)
    };
    let set_strength = move |ed: &mut Editor, v: i32| {
        ed.clip_set_effect(index, |fx| fx.strength = v as f32 / 100.0)
    };
    let set_seed =
        move |ed: &mut Editor, v: i32| ed.clip_set_effect(index, |fx| fx.seed = v.max(0) as u32);
    let ctx_kind = ctx.clone();
    let ctx_reset = ctx.clone();

    view! {
        <div class="tl-insp-row">
            <span class="section-badge">
                {if effect.is_active() { effect.kind.short() } else { "OFF" }}
            </span>
            <label class="ctl ctl-select" title="Efecto del clip">
                <span class="ctl-label">"Efecto"</span>
                <select on:change=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        ctx_kind.with(|ed| {
                            ed.clip_set_effect(index, |fx| {
                                fx.kind = ClipEffectKind::from_index(v)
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
                {num_field(ctx, "Duración (frames)", duration, 1, 120, set_duration)}
                {num_field(ctx, "Intensidad %", strength, 0, 100, set_strength)}
                {num_field(ctx, "Semilla", seed, 0, 99, set_seed)}
            </div>
            <button class="btn small" on:click=move |_| {
                ctx_reset.with(|ed| {
                    ed.clip_set_effect(index, |fx| *fx = ClipEffect::default());
                });
            }>"Quitar efecto"</button>
            <span class="section-note">
                "GrowIn escala desde 0 al empezar; Pulse late durante todo el clip; Dissolve materializa el ASCII con partículas al inicio."
            </span>
        </div>
    }
    .into_view()
}

fn source_inspector(ctx: &Ctx, index: usize) -> View {
    let Some(source) = ctx.read(|ed| ed.clip_source(index)) else {
        return note("Selecciona un clip de texto o sólido para editar su contenido.");
    };
    match source {
        ClipSource::Text(text) => {
            let scale = text.scale.clamp(1, 8) as i32;
            let fg_index = color_index(Some(text.fg));
            let bg_index = color_index(text.bg);
            let ctx_text = ctx.clone();
            let ctx_fg = ctx.clone();
            let ctx_bg = ctx.clone();
            let ctx_reset = ctx.clone();
            let set_scale = move |ed: &mut Editor, v: i32| {
                ed.clip_set_text(index, |t| t.scale = v.clamp(1, 8) as usize);
            };
            view! {
                <div class="tl-insp-row">
                    <span class="section-badge">"TXT"</span>
                    <textarea
                        class="text-layer-input"
                        rows="2"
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
                        {num_field(ctx, "Escala", scale, 1, 8, set_scale)}
                    </div>
                    <button class="btn small" on:click=move |_| {
                        ctx_reset.with(|ed| {
                            ed.clip_set_text(index, |t| {
                                *t = crate::video_edit::TextLayer::default();
                            });
                        });
                    }>"Restablecer texto"</button>
                </div>
            }
            .into_view()
        }
        ClipSource::Solid(color) => {
            let current = color_index(Some(color));
            let ctx_color = ctx.clone();
            view! {
                <div class="tl-insp-row">
                    <span class="section-badge">"SOLID"</span>
                    <label class="ctl ctl-select" title="Color de la capa">
                        <span class="ctl-label">"Color"</span>
                        <select on:change=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                let color = preset_color(v).unwrap_or([0, 0, 0]);
                                ctx_color.with(|ed| ed.clip_set_solid(index, color));
                            }
                        }>
                            <option value="1" selected=current == 1>"Negro"</option>
                            <option value="2" selected=current == 2>"Blanco"</option>
                            <option value="3" selected=current == 3>"Rojo"</option>
                            <option value="4" selected=current == 4>"Azul"</option>
                            <option value="5" selected=current == 5>"Verde"</option>
                            <option value="6" selected=current == 6>"Gris"</option>
                        </select>
                    </label>
                    <span class="section-note">
                        "Rellena el fotograma con un color plano. Combínalo con máscara, transformación y efectos como cualquier clip."
                    </span>
                </div>
            }
            .into_view()
        }
        ClipSource::Video => note(
            "Este clip usa el vídeo importado. Su contenido se edita con Clip, Máscara y Efecto.",
        ),
    }
}

fn play_inspector(ctx: &Ctx) -> View {
    let (has_video, video_speed, video_loop, video_fast) = ctx.read(|ed| {
        (
            ed.video.is_some(),
            ed.video_speed,
            ed.video_loop,
            ed.video_fast,
        )
    });
    if !has_video {
        return note("Abre un vídeo para reproducirlo y ajustar la velocidad.");
    }
    let ctx_speed_range = ctx.clone();
    let ctx_speed_number = ctx.clone();
    let ctx_speed_input = ctx.clone();
    let ctx_loop = ctx.clone();
    let ctx_fast = ctx.clone();
    let ctx_stop = ctx.clone();
    let (speed_live, set_speed_live) = create_signal(video_speed);
    let apply_speed = move |value: f32| {
        let value = value.clamp(0.1, 8.0);
        set_speed_live.set(value);
        ctx_speed_input.with_silent(|ed| ed.video_speed = value);
        let next = ctx_speed_input.ver.get_untracked().wrapping_add(1);
        ctx_speed_input.preview_ver.set(next);
    };
    view! {
        <div class="tl-insp-row">
            <label class="ctl ctl-slider" title="Velocidad de reproducción (0,1× – 8×)">
                <span class="ctl-label">"Velocidad"</span>
                <input
                    type="range"
                    min="0.1"
                    max="8"
                    step="0.05"
                    prop:value=move || format!("{:.2}", speed_live.get())
                    on:input=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                            apply_speed(v);
                        }
                    }
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                            let v = v.clamp(0.1, 8.0);
                            set_speed_live.set(v);
                            ctx_speed_range.with(|ed| ed.video_speed = v);
                        }
                    }
                />
                <input
                    class="speed-number"
                    type="number"
                    min="0.1"
                    max="8"
                    step="0.05"
                    prop:value=move || format!("{:.2}", speed_live.get())
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                            let v = v.clamp(0.1, 8.0);
                            set_speed_live.set(v);
                            ctx_speed_number.with(|ed| ed.video_speed = v);
                        }
                    }
                />
                <span class="ctl-value">{move || format!("{:.2}×", speed_live.get())}</span>
            </label>
            <label class="ctl ctl-check" title="Repetir al terminar">
                <input
                    type="checkbox"
                    prop:checked=video_loop
                    on:change=move |ev| {
                        let value = event_target_checked(&ev);
                        ctx_loop.with(|ed| ed.video_loop = value);
                    }
                />
                <span>"Bucle"</span>
            </label>
            <label class="ctl ctl-check" title="Importar vídeo en modo tono (más rápido)">
                <input
                    type="checkbox"
                    prop:checked=video_fast
                    on:change=move |ev| {
                        let value = event_target_checked(&ev);
                        ctx_fast.with(|ed| ed.video_fast = value);
                    }
                />
                <span>"Captura rápida al importar"</span>
            </label>
            <button class="btn small" on:click=move |_| actions::exec(&ctx_stop, Command::VideoStop)>
                "Detener"
            </button>
            <span class="section-note">
                "El vídeo se captura por seek (rápido). Desactiva la captura rápida para shape-match detallado."
            </span>
        </div>
    }
    .into_view()
}

fn inspector_content(ctx: &Ctx, menu: &'static str, selected: Option<usize>) -> View {
    match menu {
        "clip" => match selected {
            Some(index) => clip_inspector(ctx, index),
            None => note("Selecciona un clip en la línea de tiempo para editar su transformación."),
        },
        "mask" => match selected {
            Some(index) => mask_inspector(ctx, index),
            None => note("Selecciona un clip para aplicar una máscara o un fondo sólido."),
        },
        "fx" => match selected {
            Some(index) => fx_inspector(ctx, index),
            None => note("Selecciona un clip para animar su entrada, pulso o partículas."),
        },
        "source" => match selected {
            Some(index) => source_inspector(ctx, index),
            None => note("Selecciona un clip de texto o sólido para editar su contenido."),
        },
        "play" => play_inspector(ctx),
        _ => ().into_view(),
    }
}

#[component]
pub fn TimelineBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let exists = create_memo(move |_| {
        let _ = ctx.ver.get();
        ctx.read(|ed| ed.timeline.is_some())
    });
    view! {
        <div class="timeline-wrap">
            <Show when=move || exists.get()>
                <TimelineBoard/>
            </Show>
        </div>
    }
}

#[component]
fn TimelineBoard() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let open = create_rw_signal::<Option<&'static str>>(None);
    let ctx_playing = ctx.clone();
    let playing = create_memo(move |_| {
        let _ = ver.get();
        ctx_playing.read(|ed| ed.video_playing)
    });
    let ctx_counter = ctx.clone();
    let counter = create_memo(move |_| {
        let _ = ver.get();
        ctx_counter.read(|ed| format!("{} / {}", ed.video_frame + 1, ed.video_len().max(1)))
    });
    let ctx_snap_memo = ctx.clone();
    let snap = create_memo(move |_| {
        let _ = ver.get();
        ctx_snap_memo.read(|ed| ed.timeline.as_ref().is_some_and(|timeline| timeline.snap))
    });

    let ctx_strip_data = ctx.clone();
    let strip_data = create_memo(move |_| {
        let _ = ver.get();
        ctx_strip_data.read(|ed| {
            let Some(timeline) = ed.timeline.as_ref() else {
                return StripData {
                    clips: Vec::new(),
                    len: 1,
                    zoom: 8.0,
                    selected: None,
                    tracks: 1,
                };
            };
            StripData {
                clips: timeline
                    .clips
                    .iter()
                    .map(|clip| ClipSummary {
                        name: clip.name.clone(),
                        start: clip.start,
                        length: clip.length,
                        source_in: clip.source_in,
                        track: clip.track,
                        key_frames: clip.transform.iter().map(|key| key.frame).collect(),
                        effect: clip.effect.kind.short().to_string(),
                        source_kind: clip.source.short().to_string(),
                    })
                    .collect(),
                len: timeline.len(),
                zoom: ed.timeline_zoom.clamp(2.0, 40.0),
                selected: ed.timeline_sel,
                tracks: timeline.tracks.max(1),
            }
        })
    });

    let ctx_playhead = ctx.clone();
    let playhead_left = create_memo(move |_| {
        let _ = ver.get();
        ctx_playhead.read(|ed| {
            let zoom = ed.timeline_zoom.clamp(2.0, 40.0);
            ed.video_frame as f32 * zoom
        })
    });

    let ctx_insp_key = ctx.clone();
    let inspector_key = create_memo(move |_| {
        let _ = ver.get();
        let heading = open.get();
        let selected = ctx_insp_key.read(|ed| ed.timeline_sel);
        let source_kind = selected
            .and_then(|index| {
                ctx_insp_key.read(|ed| {
                    ed.clip_source(index).map(|source| match source {
                        ClipSource::Video => 1u8,
                        ClipSource::Text(_) => 2,
                        ClipSource::Solid(_) => 3,
                    })
                })
            })
            .unwrap_or(0);
        (heading, selected, source_kind)
    });

    let ctx_play = ctx.clone();
    let ctx_split = ctx.clone();
    let ctx_delete = ctx.clone();
    let ctx_snap = ctx.clone();
    let ctx_track = ctx.clone();
    let ctx_text = ctx.clone();
    let ctx_solid = ctx.clone();
    let ctx_zoom_in = ctx.clone();
    let ctx_zoom_out = ctx.clone();
    let ctx_inspector = ctx.clone();
    let ctx_strip = ctx.clone();

    view! {
        <div class="timeline-bar">
                    <div class="timeline-toolbar">
                        <button
                            class="tl-btn"
                            title="Reproducir o pausar (Espacio)"
                            on:click=move |_| {
                                actions::exec(&ctx_play, Command::VideoPlayPause);
                            }
                        >
                            {move || if playing.get() { icon("pause") } else { icon("play") }}
                        </button>
                        <button
                            class="tl-btn"
                            title="Dividir clip en el cursor (S)"
                            on:click=move |_| {
                                ctx_split.with(|ed| ed.timeline_split());
                            }
                        >{icon("scissors")}</button>
                        <button
                            class="tl-btn"
                            title="Borrar clip seleccionado (Supr)"
                            on:click=move |_| {
                                ctx_delete.with(|ed| ed.timeline_delete());
                            }
                        >{icon("trash")}</button>
                        <label class="tl-check" title="Imán: pega clips a bordes y al inicio">
                            <input
                                type="checkbox"
                                prop:checked=move || snap.get()
                                on:change=move |ev| {
                                    let value = event_target_checked(&ev);
                                    ctx_snap.with(|ed| {
                                        if let Some(timeline) = ed.timeline.as_mut() {
                                            timeline.snap = value;
                                        }
                                    });
                                }
                            />
                            <span>"Snap"</span>
                        </label>
                        <button
                            class="tl-btn tl-btn-wide"
                            title="Añadir una pista encima"
                            on:click=move |_| {
                                ctx_track.with(|ed| ed.timeline_add_track());
                            }
                        >"+ Pista"</button>
                        <button
                            class="tl-btn tl-btn-wide"
                            title="Añadir una capa de texto encima"
                            on:click=move |_| {
                                ctx_text.with(|ed| ed.timeline_add_text());
                            }
                        >"T Texto"</button>
                        <button
                            class="tl-btn tl-btn-wide"
                            title="Añadir una capa de color sólido"
                            on:click=move |_| {
                                ctx_solid.with(|ed| ed.timeline_add_solid());
                            }
                        >"■ Sólido"</button>
                        <div class="tl-spacer"></div>
                        {menu_button(open, "clip", "Clip")}
                        {menu_button(open, "mask", "Máscara")}
                        {menu_button(open, "fx", "Efecto")}
                        {menu_button(open, "source", "Contenido")}
                        {menu_button(open, "play", "Reproducción")}
                        <div class="tl-spacer"></div>
                        <span class="tl-counter">{move || counter.get()}</span>
                        <button
                            class="tl-btn"
                            title="Alejar timeline"
                            on:click=move |_| {
                                ctx_zoom_out.with(|ed| {
                                    ed.timeline_zoom = (ed.timeline_zoom / 1.3).clamp(2.0, 40.0);
                                });
                            }
                        >{icon("zoom-out")}</button>
                        <button
                            class="tl-btn"
                            title="Acercar timeline"
                            on:click=move |_| {
                                ctx_zoom_in.with(|ed| {
                                    ed.timeline_zoom = (ed.timeline_zoom * 1.3).clamp(2.0, 40.0);
                                });
                            }
                        >{icon("zoom-in")}</button>
                    </div>
                    {move || {
                        let (menu, selected, _source) = inspector_key.get();
                        let Some(menu) = menu else {
                            return ().into_view();
                        };
                        view! {
                            <div class="tl-inspector">
                                <div class="tl-insp-head">
                                    <span class="tl-insp-title">{menu_title(menu)}</span>
                                    <div class="tl-spacer"></div>
                                    <button
                                        class="tl-insp-close"
                                        title="Cerrar"
                                        aria-label="Cerrar"
                                        on:click=move |_| open.set(None)
                                    >{icon("close")}</button>
                                </div>
                                <div class="tl-insp-body">
                                    {inspector_content(&ctx_inspector, menu, selected)}
                                </div>
                            </div>
                        }
                        .into_view()
                    }}
                    {move || {
                        let data = strip_data.get();
                        const ROW_H: f32 = crate::video_edit::TRACK_ROW_H;
                        let StripData {
                            clips,
                            len,
                            zoom,
                            selected,
                            tracks,
                        } = data;
                        let strip_height = tracks as f32 * ROW_H;
                        let width = (len.max(1) as f32 * zoom).max(240.0);
                        let step = if zoom >= 14.0 {
                            5
                        } else if zoom >= 7.0 {
                            10
                        } else {
                            30
                        };
                        let ruler = (0..=len)
                            .step_by(step.max(1))
                            .map(|position| {
                                let left = position as f32 * zoom;
                                view! {
                                    <span class="tl-tick" style=format!("left:{left}px")>
                                        <span class="tl-tick-label">{position.to_string()}</span>
                                    </span>
                                }
                            })
                            .collect_view();

                        let ctx_clip_base = ctx_strip.clone();
                        let clips_view = clips
                            .iter()
                            .enumerate()
                            .map(|(index, clip)| {
                                let left = clip.start as f32 * zoom;
                                let clip_width = (clip.length as f32 * zoom).max(8.0);
                                let top = clip.track as f32 * ROW_H + 3.0;
                                let start = clip.start;
                                let length = clip.length;
                                let source_in = clip.source_in;
                                let name = clip.name.clone();
                                let source_kind = clip.source_kind.clone();
                                let effect = clip.effect.clone();
                                let markers = clip
                                    .key_frames
                                    .iter()
                                    .map(|frame| {
                                        view! {
                                            <span
                                                class="tl-keymark"
                                                style=format!("left:{}px", *frame as f32 * zoom)
                                                title=format!("Keyframe de transformación · frame {frame}")
                                            ></span>
                                        }
                                    })
                                    .collect_view();
                                let ctx_move = ctx_clip_base.clone();
                                let ctx_left = ctx_clip_base.clone();
                                let ctx_right = ctx_clip_base.clone();
                                let drag = move |kind: TimelineUiDragKind,
                                                 pointer_x: f32,
                                                 ed: &mut Editor| {
                                    let rect = strip_rect();
                                    let left = rect.as_ref().map(|r| r.left() as f32).unwrap_or(0.0);
                                    let top = rect.as_ref().map(|r| r.top() as f32).unwrap_or(0.0);
                                    ed.timeline_ui_drag = Some(TimelineUiDrag {
                                        kind,
                                        clip: Some(index),
                                        start_x: pointer_x,
                                        left,
                                        top,
                                        zoom: ed.timeline_zoom,
                                        orig_start: start,
                                        orig_in: source_in,
                                        orig_len: length,
                                    });
                                };
                                view! {
                                    <div
                                        class="tl-clip"
                                        class:selected=selected == Some(index)
                                        style=format!("left:{left}px;top:{top}px;width:{clip_width}px")
                                        title=format!("{name} · {length} frames · pista {}", clip.track + 1)
                                        on:pointerdown=move |ev| {
                                            ev.prevent_default();
                                            ev.stop_propagation();
                                            ctx_move.with(|ed| {
                                                ed.timeline_select(index);
                                                drag(TimelineUiDragKind::Move, ev.client_x() as f32, ed);
                                            });
                                        }
                                    >
                                        <span class="tl-clip-name">{name}</span>
                                        {(!source_kind.is_empty()).then(|| view! {
                                            <span class="tl-clip-src" title="Tipo de clip">{source_kind.clone()}</span>
                                        })}
                                        {markers}
                                        {(!effect.is_empty()).then(|| view! {
                                            <span class="tl-clip-fx" title="Efecto dinámico activo">{effect.clone()}</span>
                                        })}
                                        <span
                                            class="tl-handle tl-handle-left"
                                            title="Recortar inicio"
                                            on:pointerdown=move |ev| {
                                                ev.prevent_default();
                                                ev.stop_propagation();
                                                ctx_left.with(|ed| {
                                                    ed.timeline_select(index);
                                                    drag(TimelineUiDragKind::TrimStart, ev.client_x() as f32, ed);
                                                });
                                            }
                                        ></span>
                                        <span
                                            class="tl-handle tl-handle-right"
                                            title="Recortar final"
                                            on:pointerdown=move |ev| {
                                                ev.prevent_default();
                                                ev.stop_propagation();
                                                ctx_right.with(|ed| {
                                                    ed.timeline_select(index);
                                                    drag(TimelineUiDragKind::TrimEnd, ev.client_x() as f32, ed);
                                                });
                                            }
                                        ></span>
                                    </div>
                                }
                            })
                            .collect_view();

                        let ctx_seek = ctx_strip.clone();
                        let ctx_seek_ruler = ctx_strip.clone();
                        view! {
                            <div class="tl-scroll">
                                <div
                                    class="tl-ruler"
                                    style=format!("width:{width}px")
                                    on:pointerdown=move |ev| {
                                        let position = strip_rect()
                                            .map(|rect| {
                                                (((ev.client_x() as f32 - rect.left() as f32) / zoom)
                                                    .round()
                                                    .max(0.0)) as usize
                                            })
                                            .unwrap_or(0);
                                        ctx_seek_ruler.with(|ed| {
                                            ed.timeline_seek(position);
                                            let left = strip_rect()
                                                .map(|r| r.left() as f32)
                                                .unwrap_or(0.0);
                                            ed.timeline_ui_drag = Some(TimelineUiDrag {
                                                kind: TimelineUiDragKind::Playhead,
                                                clip: None,
                                                start_x: ev.client_x() as f32,
                                                left,
                                                top: 0.0,
                                                zoom: ed.timeline_zoom,
                                                orig_start: 0,
                                                orig_in: 0,
                                                orig_len: 0,
                                            });
                                        });
                                    }
                                >{ruler}</div>
                                <div
                                    class="tl-strip"
                                    style=format!("width:{width}px;height:{strip_height}px")
                                    on:pointerdown=move |ev| {
                                        let position = strip_rect()
                                            .map(|rect| {
                                                (((ev.client_x() as f32 - rect.left() as f32) / zoom)
                                                    .round()
                                                    .max(0.0)) as usize
                                            })
                                            .unwrap_or(0);
                                        ctx_seek.with(|ed| {
                                            ed.timeline_seek(position);
                                            let left = strip_rect()
                                                .map(|r| r.left() as f32)
                                                .unwrap_or(0.0);
                                            ed.timeline_ui_drag = Some(TimelineUiDrag {
                                                kind: TimelineUiDragKind::Playhead,
                                                clip: None,
                                                start_x: ev.client_x() as f32,
                                                left,
                                                top: 0.0,
                                                zoom: ed.timeline_zoom,
                                                orig_start: 0,
                                                orig_in: 0,
                                                orig_len: 0,
                                            });
                                        });
                                    }
                                >
                                    {clips_view}
                                    <div
                                        class="tl-playhead"
                                        style=move || format!("left:{:.1}px", playhead_left.get())
                                    ></div>
                                </div>
                            </div>
                        }
                        .into_view()
                    }}
        </div>
    }
}
