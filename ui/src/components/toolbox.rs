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
    let ctx_drag_enabled = ctx.clone();
    let ctx_drag_start = ctx.clone();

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
                let ctx_draggable = ctx_drag_enabled.clone();
                let ctx_drag_guard = ctx_drag_start.clone();
                let ctx_right = ctx_buttons.clone();
                view! {
                    <button
                        class="tool-btn"
                        class:active=move || {
                            let _ = ver.get();
                            ctx_state.read(|ed| ed.tool == tool)
                        }
                        draggable=move || {
                            let _ = ver.get();
                            ctx_draggable.read(|ed| ed.toolbox.reorder).to_string()
                        }
                        title=format!("{} ({})", tool.label(), tool.shortcut())
                        on:dragstart=move |ev| {
                            if !ctx_drag_guard.read(|ed| ed.toolbox.reorder) {
                                ev.prevent_default();
                                return;
                            }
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
                        on:contextmenu=move |ev| {
                            if tool == crate::tools::Tool::Shape {
                                ev.prevent_default();
                                ctx_right.with(|ed| {
                                    ed.tool = tool;
                                    ed.shape_menu = Some((18.0, 18.0));
                                    ed.status = "Elige una forma".into();
                                });
                            }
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
    let ctx_reorder = ctx.clone();
    let ctx_reorder_on = ctx.clone();
    let ctx_reorder_icon = ctx.clone();
    let ctx_reorder_icon2 = ctx.clone();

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
                <button
                    class="swatch swatch-fg"
                    style=format!("background:{fg_hex}")
                    title="Color de tinta"
                    on:click=move |_| {
                        let current = ctx_fg.read(|ed| ed.opts.fg);
                        ctx_fg.with(|ed| ed.open_picker("Color de tinta", current, |ed, c| ed.opts.fg = c));
                    }
                ></button>
                <button
                    class="swatch swatch-bg"
                    style=format!("background:{bg_hex}")
                    title="Color secundario / fondo"
                    on:click=move |_| {
                        let current = ctx_bg.read(|ed| ed.opts.bg);
                        ctx_bg.with(|ed| ed.open_picker("Color secundario", current, |ed, c| ed.opts.bg = c));
                    }
                ></button>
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
                {move || {
                    let _ = ver.get();
                    if !ctx_reorder_icon.read(|ed| ed.toolbox.expanded) {
                        return ().into_view();
                    }
                    let ctx_click = ctx_reorder.clone();
                    let ctx_on = ctx_reorder_on.clone();
                    let ctx_icon = ctx_reorder_icon2.clone();
                    view! {
                        <button
                            class="toolbox-toggle"
                            class:on=move || {
                                let _ = ver.get();
                                ctx_on.read(|ed| ed.toolbox.reorder)
                            }
                            title="Modo reordenar: arrastra las herramientas para cambiar el orden"
                            on:click=move |_| {
                                ctx_click.with(|ed| {
                                    ed.toolbox.reorder = !ed.toolbox.reorder;
                                    ed.persist_toolbox();
                                    ed.status = if ed.toolbox.reorder {
                                        "Reordenar: arrastra las herramientas".into()
                                    } else {
                                        "Orden de herramientas fijado".into()
                                    };
                                });
                            }
                        >
                            {move || {
                                let _ = ver.get();
                                if ctx_icon.read(|ed| ed.toolbox.reorder) { icon("check") } else { icon("move") }
                            }}
                        </button>
                    }
                    .into_view()
                }}
            </div>
            <div class="toolbox-list">{buttons}</div>
            <div class="toolbox-fill"></div>
            {colors}
        </aside>
    }
}
