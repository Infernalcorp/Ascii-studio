//! Componentes de la interfaz.

pub mod menu;
pub mod modals;
pub mod options;
pub mod panels;
pub mod status;
pub mod timeline;
pub mod toolbox;
pub mod workspace;

use std::rc::Rc;

use leptos::*;
use wasm_bindgen::JsCast;

use crate::actions::{self, Command};
use crate::editor::{Ctx, Editor, PickerDrag};
use crate::engine;
use crate::icons;
use crate::model::Rgb;

pub fn icon(name: &str) -> View {
    let markup = icons::svg(name);
    view! { <span class="ico" inner_html=markup></span> }.into_view()
}

pub fn sep() -> View {
    view! { <div class="menu-sep"></div> }.into_view()
}

pub fn slider(
    ctx: &Ctx,
    label: &'static str,
    value: i32,
    min: i32,
    max: i32,
    set: fn(&mut Editor, i32),
) -> View {
    let ctx_input = ctx.clone();
    let ctx_change = ctx.clone();
    let (live, set_live) = create_signal(value);
    view! {
        <label class="ctl ctl-slider" title=label>
            <span class="ctl-label">{label}</span>
            <input
                type="range"
                min=min
                max=max
                prop:value=move || live.get().to_string()
                on:input=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        let v = v.clamp(min, max);
                        set_live.set(v);
                        // El editor se actualiza sin reconstruir la UI (para no
                        // soltar el arrastre) y el valor visible va en vivo.
                        ctx_input.with_silent(|ed| set(ed, v));
                        let next = ctx_input.ver.get_untracked().wrapping_add(1);
                        ctx_input.preview_ver.set(next);
                    }
                }
                on:change=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        let v = v.clamp(min, max);
                        set_live.set(v);
                        ctx_change.with(|ed| set(ed, v));
                    }
                }
            />
            <span class="ctl-value">{move || live.get()}</span>
        </label>
    }
    .into_view()
}

/// Normaliza el texto de un campo numérico cuando el valor introducido quedó
/// fuera de rango (así no se queda mostrando, por ejemplo, 999 sobre un máximo 100).
fn normalize_number_input(ev: &web_sys::Event, text: &str) {
    if let Some(target) = ev
        .target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        target.set_value(text);
    }
}

/// Slider con campo numérico editable. Durante el arrastre actualiza el editor
/// en vivo sin reconstruir la UI (para no soltar el deslizador) y el número
/// refleja el valor al instante. Al soltar se confirma el cambio en toda la UI.
pub fn num_slider(
    ctx: &Ctx,
    label: &'static str,
    value: i32,
    min: i32,
    max: i32,
    set: impl Fn(&mut Editor, i32) + 'static,
) -> View {
    let set = Rc::new(set);
    let ctx_number = ctx.clone();
    let set_number = set.clone();
    let ctx_range_input = ctx.clone();
    let set_range_input = set.clone();
    let ctx_range_change = ctx.clone();
    let set_range_change = set;
    let (live, set_live) = create_signal(value);
    view! {
        <div class="ctl ctl-live" title=label>
            <span class="ctl-label">{label}</span>
            <input
                class="ctl-number"
                type="number"
                min=min.to_string()
                max=max.to_string()
                prop:value=move || live.get().to_string()
                on:change=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        let v = v.clamp(min, max);
                        normalize_number_input(&ev, &v.to_string());
                        set_live.set(v);
                        ctx_number.with(|ed| set_number(ed, v));
                    }
                }
            />
            <input
                class="ctl-range"
                type="range"
                min=min.to_string()
                max=max.to_string()
                prop:value=move || live.get().to_string()
                on:input=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        let v = v.clamp(min, max);
                        set_live.set(v);
                        ctx_range_input.with_silent(|ed| set_range_input(ed, v));
                        let next = ctx_range_input.ver.get_untracked().wrapping_add(1);
                        ctx_range_input.preview_ver.set(next);
                    }
                }
                on:change=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        let v = v.clamp(min, max);
                        set_live.set(v);
                        ctx_range_change.with(|ed| set_range_change(ed, v));
                    }
                }
            />
        </div>
    }
    .into_view()
}

/// Slider de velocidad (0,10×–8,00×) con campo numérico, para vídeo y animación.
pub fn speed_control(ctx: &Ctx, value: f32, set: impl Fn(&mut Editor, f32) + 'static) -> View {
    let set = Rc::new(set);
    let ctx_number = ctx.clone();
    let set_number = set.clone();
    let ctx_range_input = ctx.clone();
    let set_range_input = set.clone();
    let ctx_range_change = ctx.clone();
    let set_range_change = set;
    let (live, set_live) = create_signal(value);
    view! {
        <div class="ctl ctl-live" title="Velocidad de reproducción (0,10× – 8,00×)">
            <span class="ctl-label">"Velocidad"</span>
            <span class="ctl-num-wrap">
                <input
                    class="ctl-number"
                    type="number"
                    min="0.1"
                    max="8"
                    step="0.05"
                    prop:value=move || format!("{:.2}", live.get())
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                            let v = v.clamp(0.1, 8.0);
                            normalize_number_input(&ev, &format!("{v:.2}"));
                            set_live.set(v);
                            ctx_number.with(|ed| set_number(ed, v));
                        }
                    }
                />
                <span class="ctl-unit">"×"</span>
            </span>
            <input
                class="ctl-range"
                type="range"
                min="0.1"
                max="8"
                step="0.05"
                prop:value=move || format!("{:.2}", live.get())
                on:input=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                        let v = v.clamp(0.1, 8.0);
                        set_live.set(v);
                        ctx_range_input.with_silent(|ed| set_range_input(ed, v));
                        let next = ctx_range_input.ver.get_untracked().wrapping_add(1);
                        ctx_range_input.preview_ver.set(next);
                    }
                }
                on:change=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                        let v = v.clamp(0.1, 8.0);
                        set_live.set(v);
                        ctx_range_change.with(|ed| set_range_change(ed, v));
                    }
                }
            />
        </div>
    }
    .into_view()
}

pub fn check_box(
    ctx: &Ctx,
    label: &'static str,
    checked: bool,
    set: fn(&mut Editor, bool),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-check" title=label>
            <input
                type="checkbox"
                prop:checked=checked
                on:change=move |ev| {
                    let v = event_target_checked(&ev);
                    ctx2.with(|ed| set(ed, v));
                }
            />
            <span>{label}</span>
        </label>
    }
    .into_view()
}

pub fn color_field(ctx: &Ctx, label: &'static str, color: Rgb, set: fn(&mut Editor, Rgb)) -> View {
    let ctx2 = ctx.clone();
    let hex = engine::hex(color);
    view! {
        <label class="ctl ctl-color" title=label>
            <span class="ctl-label">{label}</span>
            <button
                class="color-chip"
                style=format!("background:{hex}")
                title=format!("{label}: {hex}")
                on:click=move |_| {
                    ctx2.with(|ed| ed.open_picker(label, color, set));
                }
            ></button>
        </label>
    }
    .into_view()
}

const PICKER_PRESETS: [Rgb; 12] = [
    [255, 255, 255],
    [198, 198, 198],
    [110, 110, 110],
    [0, 0, 0],
    [255, 90, 90],
    [255, 138, 90],
    [255, 209, 102],
    [124, 246, 255],
    [90, 209, 176],
    [201, 167, 255],
    [255, 90, 220],
    [90, 130, 255],
];

/// Selector de color propio: área HS arrastrable, matiz, hex y paletas.
/// Sustituye al diálogo nativo de Windows dentro de WebView2, que se cierra al
/// hacer clic y no deja ajustar el color arrastrando.
#[component]
pub fn ColorPickerOverlay() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_data = ctx.clone();
    let body = move || {
        let _ = ver.get();
        let Some((label, rgb, h, s, v)) = ctx_data.read(|ed| {
            ed.picker.as_ref().map(|picker| {
                (
                    picker.label.clone(),
                    picker.rgb,
                    picker.h,
                    picker.s,
                    picker.v,
                )
            })
        }) else {
            return ().into_view();
        };
        let hex = engine::hex(rgb);
        let ctx_close = ctx_data.clone();
        let ctx_sv = ctx_data.clone();
        let ctx_hue = ctx_data.clone();
        let ctx_hex = ctx_data.clone();
        let ctx_preset = ctx_data.clone();
        let sv_style = format!(
            "background: linear-gradient(to top, #000, rgba(0,0,0,0)), linear-gradient(to right, #fff, rgba(255,255,255,0)), hsl({h:.0}, 100%, 50%);"
        );
        let sv_thumb = format!("left:{:.2}%; top:{:.2}%", s * 100.0, (1.0 - v) * 100.0);
        let hue_thumb = format!("left:{:.2}%", h / 360.0 * 100.0);
        let presets = PICKER_PRESETS
            .iter()
            .map(|color| {
                let hex = engine::hex(*color);
                let ctx_click = ctx_preset.clone();
                view! {
                    <button
                        class="picker-preset"
                        style=format!("background:{hex}")
                        title=hex
                        on:click=move |_| ctx_click.with(|ed| ed.picker_set_rgb(*color))
                    ></button>
                }
            })
            .collect_view();
        view! {
            <div
                class="picker-backdrop"
                on:click=move |_| ctx_close.with(|ed| ed.close_picker())
            >
                <div class="picker" on:click=move |ev| ev.stop_propagation()>
                    <div class="picker-head">
                        <span class="picker-title">"Color"</span>
                        <span class="picker-label">{label}</span>
                    </div>
                    <div
                        class="picker-sv"
                        style=sv_style
                        on:pointerdown=move |ev| {
                            ev.prevent_default();
                            let rect = web_sys::window()
                                .and_then(|window| window.document())
                                .and_then(|document| document.query_selector(".picker-sv").ok().flatten())
                                .map(|element| element.get_bounding_client_rect());
                            if let Some(rect) = rect {
                                ctx_sv.with(|ed| {
                                    if let Some(picker) = ed.picker.as_mut() {
                                        picker.drag = Some((
                                            PickerDrag::Sv,
                                            rect.left() as f32,
                                            rect.top() as f32,
                                            rect.width() as f32,
                                            rect.height() as f32,
                                        ));
                                    }
                                    ed.picker_drag_sv(
                                        ev.client_x() as f32,
                                        ev.client_y() as f32,
                                        rect.left() as f32,
                                        rect.top() as f32,
                                        rect.width() as f32,
                                        rect.height() as f32,
                                    );
                                });
                            }
                        }
                    >
                        <span class="picker-thumb" style=sv_thumb></span>
                    </div>
                    <div
                        class="picker-hue"
                        on:pointerdown=move |ev| {
                            ev.prevent_default();
                            let rect = web_sys::window()
                                .and_then(|window| window.document())
                                .and_then(|document| document.query_selector(".picker-hue").ok().flatten())
                                .map(|element| element.get_bounding_client_rect());
                            if let Some(rect) = rect {
                                ctx_hue.with(|ed| {
                                    if let Some(picker) = ed.picker.as_mut() {
                                        picker.drag = Some((
                                            PickerDrag::Hue,
                                            rect.left() as f32,
                                            rect.top() as f32,
                                            rect.width() as f32,
                                            rect.height() as f32,
                                        ));
                                    }
                                    ed.picker_drag_hue(
                                        ev.client_x() as f32,
                                        rect.left() as f32,
                                        rect.width() as f32,
                                    );
                                });
                            }
                        }
                    >
                        <span class="picker-hue-thumb" style=hue_thumb></span>
                    </div>
                    <div class="picker-row">
                        <span class="picker-preview" style=format!("background:{hex}")></span>
                        <input
                            class="picker-hex"
                            type="text"
                            prop:value=hex
                            on:change=move |ev| {
                                if let Some(color) = engine::parse_hex(&event_target_value(&ev)) {
                                    ctx_hex.with(|ed| ed.picker_set_rgb(color));
                                }
                            }
                        />
                    </div>
                    <div class="picker-presets">{presets}</div>
                    <div class="picker-foot">
                        <button class="btn primary" on:click={
                            let ctx = ctx_data.clone();
                            move |_| ctx.with(|ed| ed.close_picker())
                        }>"Listo"</button>
                    </div>
                </div>
            </div>
        }
        .into_view()
    };
    view! { <div class="picker-layer">{body}</div> }
}

pub fn select_field(
    ctx: &Ctx,
    label: &'static str,
    options: Vec<(&'static str, i32)>,
    current: i32,
    set: fn(&mut Editor, i32),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-select" title=label>
            <span class="ctl-label">{label}</span>
            <select on:change=move |ev| {
                if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                    ctx2.with(|ed| set(ed, v));
                }
            }>
                {options.into_iter().map(|(name, value)| view! {
                    <option value=value.to_string() selected=value == current>{name}</option>
                }).collect_view()}
            </select>
        </label>
    }
    .into_view()
}

pub fn text_field(
    ctx: &Ctx,
    label: &'static str,
    value: String,
    wide: bool,
    set: fn(&mut Editor, String),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-text" class:wide=wide title=label>
            <span class="ctl-label">{label}</span>
            <input
                type="text"
                prop:value=value
                on:input=move |ev| {
                    let v = event_target_value(&ev);
                    ctx2.with(|ed| set(ed, v));
                }
            />
        </label>
    }
    .into_view()
}

pub fn char_field(ctx: &Ctx, value: char) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-char" title="Carácter a pintar">
            <span class="ctl-label">Carácter</span>
            <input
                class="char-input"
                type="text"
                maxlength="1"
                prop:value=value.to_string()
                on:input=move |ev| {
                    let text = event_target_value(&ev);
                    if let Some(c) = text.chars().next() {
                        ctx2.with(|ed| ed.opts.ch = c);
                    }
                }
            />
        </label>
    }
    .into_view()
}

pub fn icon_button(icon_name: &'static str, title: &'static str, cmd: Command, ctx: &Ctx) -> View {
    let ctx2 = ctx.clone();
    view! {
        <button class="mini-btn" title=title on:click=move |_| actions::exec(&ctx2, cmd)>
            {icon(icon_name)}
        </button>
    }
    .into_view()
}
