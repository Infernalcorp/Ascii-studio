//! Caja de herramientas flotante: arrastrable, reordenable y persistente.
//!
//! El panel se acopla a la izquierda por defecto, pero el asa permite soltarlo
//! en cualquier punto de la ventana (como el toolbar de Illustrator). El orden
//! de las herramientas y la posición se guardan en `localStorage`.

use leptos::*;

use crate::components::icon;
use crate::editor::Ctx;
use crate::engine;

#[component]
pub fn Toolbox() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let drag_index = create_rw_signal::<Option<usize>>(None);

    let ctx_class = ctx.clone();
    let ctx_expanded = ctx.clone();
    let toolbox_class = move || {
        let _ = ver.get();
        let (floating, expanded) = ctx_class.read(|ed| (ed.toolbox.floating, ed.toolbox.expanded));
        let mut classes = String::from("toolbox");
        if floating {
            classes.push_str(" floating");
        }
        if expanded {
            classes.push_str(" expanded");
        }
        classes
    };
    let toolbox_style = move || {
        let _ = ver.get();
        ctx_expanded.read(|ed| {
            if ed.toolbox.floating {
                format!("left:{}px;top:{}px;", ed.toolbox.x, ed.toolbox.y)
            } else {
                String::new()
            }
        })
    };

    let ctx_buttons = ctx.clone();
    let buttons = move || {
        let _ = ver.get();
        let order = ctx_buttons.read(|ed| ed.tool_order.clone());
        order
            .into_iter()
            .enumerate()
            .map(|(index, tool)| {
                let ctx_click = ctx_buttons.clone();
                let ctx_state = ctx_buttons.clone();
                let ctx_drop = ctx_buttons.clone();
                view! {
                    <button
                        class="tool-btn"
                        class:active=move || {
                            let _ = ver.get();
                            ctx_state.read(|ed| ed.tool == tool)
                        }
                        draggable="true"
                        title=format!("{} ({})", tool.label(), tool.shortcut())
                        on:dragstart=move |ev| {
                            ev.prevent_default();
                            drag_index.set(Some(index));
                        }
                        on:dragover=move |ev| ev.prevent_default()
                        on:drop=move |ev| {
                            ev.prevent_default();
                            if let Some(from) = drag_index.get() {
                                ctx_drop.with(|ed| ed.reorder_tool(from, index));
                                drag_index.set(None);
                            }
                        }
                        on:click=move |_| {
                            ctx_click.with(|ed| {
                                ed.tool = tool;
                                ed.status = format!("{} ({})", tool.label(), tool.shortcut());
                            });
                        }
                    >
                        {icon(tool.icon())}
                        <span class="tool-label">{tool.label()}</span>
                        <span class="tool-key">{tool.shortcut()}</span>
                    </button>
                }
            })
            .collect_view()
    };

    let ctx_grip = ctx.clone();
    let ctx_dock = ctx.clone();
    let ctx_expand = ctx.clone();
    let ctx_dock_title = ctx.clone();
    let ctx_expand_title = ctx.clone();
    let ctx_dock_icon = ctx.clone();
    let ctx_expand_icon = ctx.clone();

    let ctx_colors = ctx.clone();
    let colors = move || {
        let _ = ver.get();
        let (fg, bg) = ctx_colors.read(|ed| (ed.opts.fg, ed.opts.bg));
        let fg_hex = engine::hex(fg);
        let bg_hex = engine::hex(bg);
        let ctx_fg = ctx_colors.clone();
        let ctx_bg = ctx_colors.clone();
        let ctx_swap = ctx_colors.clone();
        view! {
            <div class="swatches">
                <label class="swatch swatch-fg" style=format!("background:{fg_hex}") title="Color de tinta">
                    <input
                        type="color"
                        prop:value=fg_hex
                        on:input=move |ev| {
                            if let Some(c) = engine::parse_hex(&event_target_value(&ev)) {
                                ctx_fg.with(|ed| ed.opts.fg = c);
                            }
                        }
                    />
                </label>
                <label class="swatch swatch-bg" style=format!("background:{bg_hex}") title="Color secundario / fondo">
                    <input
                        type="color"
                        prop:value=bg_hex
                        on:input=move |ev| {
                            if let Some(c) = engine::parse_hex(&event_target_value(&ev)) {
                                ctx_bg.with(|ed| ed.opts.bg = c);
                            }
                        }
                    />
                </label>
                <button
                    class="swap-btn"
                    title="Intercambiar colores (X)"
                    on:click=move |_| {
                        ctx_swap.with(|ed| std::mem::swap(&mut ed.opts.fg, &mut ed.opts.bg));
                    }
                >
                    {icon("swap")}
                </button>
            </div>
        }
        .into_view()
    };

    view! {
        <aside class=toolbox_class style=toolbox_style>
            <div class="toolbox-head">
                <button
                    class="toolbox-grip"
                    title="Arrastrar la caja de herramientas"
                    on:pointerdown=move |ev| {
                        ev.prevent_default();
                        ev.stop_propagation();
                        ctx_grip.with(|ed| {
                            let rect = web_sys::window()
                                .and_then(|window| window.document())
                                .and_then(|document| document.query_selector(".toolbox").ok().flatten())
                                .map(|element| element.get_bounding_client_rect());
                            if let Some(rect) = rect {
                                ed.start_toolbox_drag(
                                    (ev.client_x() as f32, ev.client_y() as f32),
                                    rect.left() as f32,
                                    rect.top() as f32,
                                );
                            }
                        });
                    }
                >
                    {icon("grip")}
                </button>
                <button
                    class="toolbox-toggle"
                    title=move || {
                        let _ = ver.get();
                        if ctx_dock_title.read(|ed| ed.toolbox.floating) {
                            "Acoplar a la izquierda"
                        } else {
                            "Flotar"
                        }
                    }
                    on:click=move |_| {
                        ctx_dock.with(|ed| {
                            ed.toolbox.floating = !ed.toolbox.floating;
                            ed.persist_toolbox();
                            ed.status = if ed.toolbox.floating {
                                "Caja de herramientas flotante".into()
                            } else {
                                "Caja de herramientas acoplada".into()
                            };
                        });
                    }
                >
                    {move || {
                        let _ = ver.get();
                        if ctx_dock_icon.read(|ed| ed.toolbox.floating) { icon("dock") } else { icon("float") }
                    }}
                </button>
                <button
                    class="toolbox-toggle"
                    title=move || {
                        let _ = ver.get();
                        if ctx_expand_title.read(|ed| ed.toolbox.expanded) {
                            "Modo compacto"
                        } else {
                            "Mostrar nombres"
                        }
                    }
                    on:click=move |_| {
                        ctx_expand.with(|ed| {
                            ed.toolbox.expanded = !ed.toolbox.expanded;
                            ed.persist_toolbox();
                        });
                    }
                >
                    {move || {
                        let _ = ver.get();
                        if ctx_expand_icon.read(|ed| ed.toolbox.expanded) { icon("collapse") } else { icon("expand") }
                    }}
                </button>
            </div>
            <div class="toolbox-list">{buttons}</div>
            <div class="toolbox-fill"></div>
            {colors}
        </aside>
    }
}
