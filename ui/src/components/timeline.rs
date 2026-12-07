//! Línea de tiempo de vídeo estilo CapCut: clips, cortes y playhead.

use leptos::*;

use crate::actions::{self, Command};
use crate::components::icon;
use crate::editor::{Ctx, TimelineUiDrag, TimelineUiDragKind};

fn strip_rect() -> Option<web_sys::DomRect> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.query_selector(".tl-strip").ok().flatten())
        .map(|element| element.get_bounding_client_rect())
}

#[component]
pub fn TimelineBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_data = ctx.clone();
    let body = move || {
        let _ = ver.get();
        let Some((clips, frame, len, zoom, selected, snap, playing, tracks)) =
            ctx_data.read(|ed| {
                ed.timeline.as_ref().map(|timeline| {
                    (
                        timeline
                            .clips
                            .iter()
                            .map(|clip| {
                                (
                                    clip.name.clone(),
                                    clip.start,
                                    clip.length,
                                    clip.source_in,
                                    clip.source_len,
                                    clip.transform
                                        .iter()
                                        .map(|key| key.frame)
                                        .collect::<Vec<_>>(),
                                    clip.effect.kind.short().to_string(),
                                    clip.track,
                                    clip.source.short().to_string(),
                                )
                            })
                            .collect::<Vec<_>>(),
                        ed.video_frame,
                        timeline.len(),
                        ed.timeline_zoom.clamp(2.0, 40.0),
                        ed.timeline_sel,
                        timeline.snap,
                        ed.video_playing,
                        timeline.tracks.max(1),
                    )
                })
            })
        else {
            return ().into_view();
        };
        const ROW_H: f32 = crate::video_edit::TRACK_ROW_H;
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
            .step_by(step)
            .map(|position| {
                let left = position as f32 * zoom;
                view! {
                    <span class="tl-tick" style=format!("left:{left}px")>
                        <span class="tl-tick-label">{position.to_string()}</span>
                    </span>
                }
            })
            .collect_view();

        let ctx_clip = ctx_data.clone();
        let clips_view = clips
            .iter()
            .enumerate()
            .map(
                |(index, (name, start, length, source_in, _source_len, key_frames, fx, track, src_kind))| {
                    let left = *start as f32 * zoom;
                    let clip_width = (*length as f32 * zoom).max(8.0);
                    let top = *track as f32 * ROW_H + 3.0;
                    let start = *start;
                    let length = *length;
                    let source_in = *source_in;
                    let name = name.clone();
                let markers = key_frames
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
                let ctx_move = ctx_clip.clone();
                let ctx_left = ctx_clip.clone();
                let ctx_right = ctx_clip.clone();
                let drag = move |kind: TimelineUiDragKind,
                                 pointer_x: f32,
                                 ed: &mut crate::editor::Editor| {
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
                        title=format!("{name} · {length} frames · pista {}", *track + 1)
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
                        {(!src_kind.is_empty()).then(|| view! {
                            <span class="tl-clip-src" title="Tipo de clip">{src_kind.clone()}</span>
                        })}
                        {markers}
                        {(!fx.is_empty()).then(|| view! {
                            <span class="tl-clip-fx" title="Efecto dinámico activo">{fx.clone()}</span>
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

        let playhead = frame as f32 * zoom;
        let ctx_seek = ctx_data.clone();
        let ctx_seek_ruler = ctx_data.clone();
        let ctx_play = ctx_data.clone();
        let ctx_split = ctx_data.clone();
        let ctx_delete = ctx_data.clone();
        let ctx_snap = ctx_data.clone();
        let ctx_zoom_in = ctx_data.clone();
        let ctx_zoom_out = ctx_data.clone();
        let ctx_add_track = ctx_data.clone();
        let ctx_add_text = ctx_data.clone();
        let ctx_add_solid = ctx_data.clone();

        view! {
            <div class="timeline-bar">
                <div class="timeline-toolbar">
                    <button
                        class="tl-btn"
                        title="Reproducir o pausar (Espacio)"
                        on:click=move |_| {
                            let cmd = ctx_play.read(|ed| {
                                if ed.anim.is_some() {
                                    Command::AnimPlayPause
                                } else {
                                    Command::VideoPlayPause
                                }
                            });
                            actions::exec(&ctx_play, cmd);
                        }
                    >
                        {if playing { icon("pause") } else { icon("play") }}
                    </button>
                    <button class="tl-btn" title="Dividir clip en el cursor (S)" on:click=move |_| {
                        ctx_split.with(|ed| {
                            ed.timeline_split();
                        });
                    }>{icon("scissors")}</button>
                    <button class="tl-btn" title="Borrar clip seleccionado (Supr)" on:click=move |_| {
                        ctx_delete.with(|ed| {
                            ed.timeline_delete();
                        });
                    }>{icon("trash")}</button>
                    <label class="tl-check" title="Imán: pega clips a bordes y al inicio">
                        <input
                            type="checkbox"
                            prop:checked=snap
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
                            ctx_add_track.with(|ed| {
                                ed.timeline_add_track();
                            });
                        }
                    >"+ Pista"</button>
                    <button
                        class="tl-btn tl-btn-wide"
                        title="Añadir una capa de texto encima"
                        on:click=move |_| {
                            ctx_add_text.with(|ed| {
                                ed.timeline_add_text();
                            });
                        }
                    >"T Texto"</button>
                    <button
                        class="tl-btn tl-btn-wide"
                        title="Añadir una capa de color sólido"
                        on:click=move |_| {
                            ctx_add_solid.with(|ed| {
                                ed.timeline_add_solid();
                            });
                        }
                    >"■ Sólido"</button>
                    <div class="tl-spacer"></div>
                    <span class="tl-counter">{format!("{} / {}", frame + 1, len.max(1))}</span>
                    <button class="tl-btn" title="Alejar timeline" on:click=move |_| {
                        ctx_zoom_out.with(|ed| ed.timeline_zoom = (ed.timeline_zoom / 1.3).clamp(2.0, 40.0));
                    }>{icon("zoom-out")}</button>
                    <button class="tl-btn" title="Acercar timeline" on:click=move |_| {
                        ctx_zoom_in.with(|ed| ed.timeline_zoom = (ed.timeline_zoom * 1.3).clamp(2.0, 40.0));
                    }>{icon("zoom-in")}</button>
                </div>
                <div class="tl-scroll">
                    <div
                        class="tl-ruler"
                        style=format!("width:{width}px")
                        on:pointerdown=move |ev| {
                            let position = strip_rect()
                                .map(|rect| {
                                    (((ev.client_x() as f32 - rect.left() as f32) / zoom).round()
                                        .max(0.0)) as usize
                                })
                                .unwrap_or(0);
                            ctx_seek_ruler.with(|ed| {
                                ed.timeline_seek(position);
                                let left = strip_rect().map(|r| r.left() as f32).unwrap_or(0.0);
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
                                    (((ev.client_x() as f32 - rect.left() as f32) / zoom).round()
                                        .max(0.0)) as usize
                                })
                                .unwrap_or(0);
                            ctx_seek.with(|ed| {
                                ed.timeline_seek(position);
                                let left = strip_rect().map(|r| r.left() as f32).unwrap_or(0.0);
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
                        <div class="tl-playhead" style=format!("left:{playhead}px")></div>
                    </div>
                </div>
            </div>
        }
        .into_view()
    };
    view! { <div class="timeline-wrap">{body}</div> }
}
