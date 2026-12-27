//! Barra de menús y menús desplegables.

use leptos::*;
use wasm_bindgen::JsCast;

use crate::actions::{self, Command};
use crate::components::{icon, sep};
use crate::editor::{Ctx, Editor};

fn close_menu(ctx: &Ctx) {
    if let Some(open) = use_context::<RwSignal<Option<&'static str>>>() {
        open.set(None);
    }
    ctx.with(|ed| ed.menu_open = false);
}

fn always(_ed: &Editor) -> bool {
    true
}

fn has_source(ed: &Editor) -> bool {
    ed.source.is_some()
}

fn has_video(ed: &Editor) -> bool {
    ed.video.is_some()
}

fn has_anim(ed: &Editor) -> bool {
    ed.anim.is_some()
}

fn has_exportable(ed: &Editor) -> bool {
    ed.source.is_some() || ed.video.is_some() || ed.anim.is_some()
}

fn item(ctx: &Ctx, label: &'static str, key: &'static str, cmd: Command) -> View {
    item_enabled(ctx, label, key, cmd, always)
}

/// Ítem de menú que se habilita solo cuando el estado abierto lo permite.
fn item_enabled(
    ctx: &Ctx,
    label: &'static str,
    key: &'static str,
    cmd: Command,
    enabled: fn(&Editor) -> bool,
) -> View {
    let ctx_click = ctx.clone();
    let ctx_enabled = ctx.clone();
    let ctx_close = ctx.clone();
    view! {
        <button
            class="menu-item"
            role="menuitem"
            disabled=move || {
                let _ = ctx_enabled.ver.get();
                !ctx_enabled.read(enabled)
            }
            on:click=move |_| {
                if ctx_click.read(enabled) {
                    actions::exec(&ctx_click, cmd);
                    close_menu(&ctx_close);
                }
            }
        >
            <span class="mi-check"></span>
            <span class="mi-label">{label}</span>
            <span class="mi-key">{key}</span>
        </button>
    }
    .into_view()
}

fn check_item(
    ctx: &Ctx,
    label: &'static str,
    key: &'static str,
    cmd: Command,
    is_on: fn(&Editor) -> bool,
) -> View {
    let ctx2 = ctx.clone();
    let ctx3 = ctx.clone();
    let ctx_close = ctx.clone();
    let check = move || {
        let _ = ctx3.ver.get();
        if ctx3.read(is_on) {
            "✓"
        } else {
            ""
        }
    };
    view! {
        <button class="menu-item" role="menuitem" on:click=move |_| {
            actions::exec(&ctx2, cmd);
            close_menu(&ctx_close);
        }>
            <span class="mi-check">{check}</span>
            <span class="mi-label">{label}</span>
            <span class="mi-key">{key}</span>
        </button>
    }
    .into_view()
}

fn menu_items(doc: &web_sys::Document) -> Vec<web_sys::Element> {
    doc.query_selector(".menu .dropdown:not(.hidden)")
        .ok()
        .flatten()
        .and_then(|dropdown| {
            dropdown
                .query_selector_all(".menu-item:not(:disabled)")
                .ok()
        })
        .map(|list| {
            (0..list.length())
                .filter_map(|i| list.item(i))
                .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn focus_menu_item(doc: &web_sys::Document, delta: i32) {
    let items = menu_items(doc);
    if items.is_empty() {
        return;
    }
    let active = doc.active_element();
    let current = active.and_then(|a| items.iter().position(|el| el.is_same_node(Some(&a))));
    let next = match current {
        Some(i) => (i as i32 + delta).rem_euclid(items.len() as i32) as usize,
        None => {
            if delta >= 0 {
                0
            } else {
                items.len() - 1
            }
        }
    };
    if let Some(el) = items
        .get(next)
        .and_then(|e| e.dyn_ref::<web_sys::HtmlElement>())
    {
        let _ = el.focus();
    }
}

fn focus_menu_edge(doc: &web_sys::Document, first: bool) {
    let items = menu_items(doc);
    let item = if first { items.first() } else { items.last() };
    if let Some(el) = item.and_then(|e| e.dyn_ref::<web_sys::HtmlElement>()) {
        let _ = el.focus();
    }
}

fn menu_root(name: &'static str, open: RwSignal<Option<&'static str>>, items: Vec<View>) -> View {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ctx_enter = ctx.clone();
    let ctx_menu = ctx.clone();
    let ctx_key = ctx.clone();
    view! {
        <div
            class="menu"
            role="none"
            on:mouseenter=move |_| {
                if open.get_untracked().is_some() {
                    open.set(Some(name));
                    ctx_enter.with(|ed| ed.menu_open = true);
                }
            }
        >
            <button
                class="menu-btn"
                role="menuitem"
                aria-haspopup="menu"
                attr:aria-expanded=move || {
                    if open.get() == Some(name) {
                        "true"
                    } else {
                        "false"
                    }
                }
                class:active=move || open.get() == Some(name)
                on:click=move |_| {
                    let next = if open.get_untracked() == Some(name) {
                        None
                    } else {
                        Some(name)
                    };
                    open.set(next);
                    ctx_menu.with(|ed| ed.menu_open = next.is_some());
                }
                on:keydown=move |ev| {
                    if ev.key() == "ArrowDown" {
                        ev.prevent_default();
                        open.set(Some(name));
                        ctx_key.with(|ed| ed.menu_open = true);
                        leptos::set_timeout(
                            move || {
                                if let Some(doc) =
                                    web_sys::window().and_then(|w| w.document())
                                {
                                    focus_menu_edge(&doc, true);
                                }
                            },
                            std::time::Duration::from_millis(0),
                        );
                    }
                }
            >
                {name}
            </button>
            <div
                class="dropdown"
                role="menu"
                aria-label=name
                class:hidden=move || open.get() != Some(name)
            >{items}</div>
        </div>
    }
    .into_view()
}

#[component]
pub fn MenuBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let open = create_rw_signal::<Option<&'static str>>(None);
    provide_context(open);
    let ctx_esc = ctx.clone();
    let ctx_leave = ctx.clone();
    let open_esc = open;
    window_event_listener(ev::keydown, move |ev| {
        if open_esc.get_untracked().is_none() {
            return;
        }
        let key = ev.key();
        if key == "Escape" {
            ev.prevent_default();
            open_esc.set(None);
            ctx_esc.with(|ed| ed.menu_open = false);
            return;
        }
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        match key.as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                focus_menu_item(&doc, 1);
            }
            "ArrowUp" => {
                ev.prevent_default();
                focus_menu_item(&doc, -1);
            }
            "Home" => {
                ev.prevent_default();
                focus_menu_edge(&doc, true);
            }
            "End" => {
                ev.prevent_default();
                focus_menu_edge(&doc, false);
            }
            "ArrowRight" | "ArrowLeft" => {
                ev.prevent_default();
                let current = open_esc.get_untracked();
                let buttons: Vec<web_sys::Element> = doc
                    .query_selector_all(".menu-btn")
                    .ok()
                    .map(|list| {
                        (0..list.length())
                            .filter_map(|i| list.item(i))
                            .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
                            .collect()
                    })
                    .unwrap_or_default();
                let Some(index) = buttons.iter().position(|b| {
                    b.text_content().map(|t| t.trim().to_string()).as_deref() == current
                }) else {
                    return;
                };
                let len = buttons.len() as i32;
                let step = if key == "ArrowRight" { 1 } else { -1 };
                let next = ((index as i32 + step).rem_euclid(len)) as usize;
                let target = buttons[next].clone();
                open_esc.set(None);
                ctx_esc.with(|ed| ed.menu_open = false);
                leptos::set_timeout(
                    move || {
                        if let Some(el) = target.dyn_ref::<web_sys::HtmlElement>() {
                            el.click();
                        }
                        leptos::set_timeout(
                            move || {
                                if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                                    focus_menu_edge(&doc, true);
                                }
                            },
                            std::time::Duration::from_millis(0),
                        );
                    },
                    std::time::Duration::from_millis(0),
                );
            }
            _ => {}
        }
    });

    let ctx_file = ctx.clone();
    let file_items = vec![
        item(&ctx_file, "Nuevo documento…", "Ctrl+N", Command::NewDoc),
        item(&ctx_file, "Abrir imagen…", "Ctrl+O", Command::OpenImage),
        item(&ctx_file, "Abrir vídeo…", "", Command::OpenVideo),
        item(
            &ctx_file,
            "Abrir proyecto…",
            "Ctrl+Shift+O",
            Command::OpenProject,
        ),
        sep(),
        item(
            &ctx_file,
            "Guardar proyecto .ascs.json",
            "Ctrl+S",
            Command::SaveProject,
        ),
        sep(),
        item_enabled(
            &ctx_file,
            "Exportar PNG",
            "Ctrl+E",
            Command::ExportPng,
            has_exportable,
        ),
        item_enabled(
            &ctx_file,
            "Exportar TXT",
            "",
            Command::ExportTxt,
            has_exportable,
        ),
        item_enabled(
            &ctx_file,
            "Exportar HTML coloreado",
            "",
            Command::ExportHtml,
            has_exportable,
        ),
        item_enabled(
            &ctx_file,
            "Exportar SVG",
            "",
            Command::ExportSvg,
            has_exportable,
        ),
        item_enabled(
            &ctx_file,
            "Exportar ANSI",
            "",
            Command::ExportAnsi,
            has_exportable,
        ),
        item_enabled(
            &ctx_file,
            "Exportar GIF (vídeo)",
            "",
            Command::VideoExportGif,
            has_video,
        ),
        item_enabled(
            &ctx_file,
            "Exportar vídeo WebM",
            "",
            Command::VideoExportWebm,
            has_video,
        ),
        item_enabled(
            &ctx_file,
            "Exportar GIF (animación)",
            "",
            Command::AnimExportGif,
            has_anim,
        ),
        item_enabled(
            &ctx_file,
            "Exportar WebM (animación)",
            "",
            Command::AnimExportWebm,
            has_anim,
        ),
        sep(),
        item(
            &ctx_file,
            "Copiar ASCII al portapapeles",
            "Ctrl+Shift+C",
            Command::CopyAscii,
        ),
    ];

    let ctx_edit = ctx.clone();
    let edit_items = vec![
        item(&ctx_edit, "Deshacer", "Ctrl+Z", Command::Undo),
        item(&ctx_edit, "Rehacer", "Ctrl+Y", Command::Redo),
        sep(),
        item(&ctx_edit, "Cortar", "Ctrl+X", Command::Cut),
        item(&ctx_edit, "Copiar", "Ctrl+C", Command::Copy),
        item(&ctx_edit, "Pegar como capa", "Ctrl+V", Command::Paste),
        sep(),
        item(&ctx_edit, "Borrar selección", "Supr", Command::Delete),
    ];

    let ctx_img = ctx.clone();
    let image_items = vec![
        item_enabled(
            &ctx_img,
            "Ajustes de importación…",
            "",
            Command::ImportSettings,
            has_source,
        ),
        item_enabled(
            &ctx_img,
            "Reconvertir desde la fuente",
            "",
            Command::Reconvert,
            has_source,
        ),
        sep(),
        item_enabled(
            &ctx_img,
            "Auto niveles",
            "",
            Command::AutoLevels,
            has_source,
        ),
        item_enabled(
            &ctx_img,
            "Escala de grises",
            "",
            Command::Grayscale,
            has_source,
        ),
        item_enabled(
            &ctx_img,
            "Invertir colores",
            "",
            Command::InvertColors,
            has_source,
        ),
        sep(),
        item(&ctx_img, "Tamaño del lienzo…", "", Command::ResizeCanvas),
    ];

    let ctx_layer = ctx.clone();
    let layer_items = vec![
        item(&ctx_layer, "Nueva capa", "Ctrl+Shift+N", Command::NewLayer),
        item(
            &ctx_layer,
            "Duplicar capa",
            "Ctrl+J",
            Command::DuplicateLayer,
        ),
        item(&ctx_layer, "Eliminar capa", "", Command::DeleteLayer),
        sep(),
        item(
            &ctx_layer,
            "Fusionar hacia abajo",
            "Ctrl+M",
            Command::MergeDown,
        ),
        item(&ctx_layer, "Aplanar imagen", "", Command::Flatten),
        sep(),
        item(&ctx_layer, "Subir capa", "Ctrl+]", Command::LayerUp),
        item(&ctx_layer, "Bajar capa", "Ctrl+[", Command::LayerDown),
    ];

    let ctx_sel = ctx.clone();
    let sel_items = vec![
        item(&ctx_sel, "Seleccionar todo", "Ctrl+A", Command::SelectAll),
        item(&ctx_sel, "Deseleccionar", "Ctrl+D", Command::Deselect),
        item(
            &ctx_sel,
            "Invertir selección",
            "Ctrl+Shift+I",
            Command::InvertSelection,
        ),
        sep(),
        item(&ctx_sel, "Suavizar borde", "", Command::FeatherSelection),
        item(&ctx_sel, "Cerrar huecos", "", Command::SmoothSelection),
        sep(),
        item(
            &ctx_sel,
            "Quitar fondo de la capa",
            "",
            Command::RemoveBackground,
        ),
        item(&ctx_sel, "Seleccionar fondo", "", Command::SelectBackground),
    ];

    let ctx_view = ctx.clone();
    let view_items = vec![
        check_item(&ctx_view, "Rejilla", "Ctrl+'", Command::ToggleGrid, |ed| {
            ed.view.show_grid
        }),
        check_item(&ctx_view, "Reglas", "", Command::ToggleRulers, |ed| {
            ed.view.show_rulers
        }),
        check_item(&ctx_view, "Damero", "", Command::ToggleChecker, |ed| {
            ed.view.checker
        }),
        sep(),
        item(&ctx_view, "Ajustar a ventana", "Ctrl+0", Command::Fit),
        item(&ctx_view, "Zoom 100%", "Ctrl+1", Command::Zoom100),
        item(&ctx_view, "Acercar", "Ctrl++", Command::ZoomIn),
        item(&ctx_view, "Alejar", "Ctrl+-", Command::ZoomOut),
    ];

    let ctx_video = ctx.clone();
    let video_items = vec![
        item(&ctx_video, "Abrir vídeo…", "", Command::OpenVideo),
        sep(),
        item_enabled(
            &ctx_video,
            "Reproducir / Pausar",
            "Espacio",
            Command::VideoPlayPause,
            has_video,
        ),
        item_enabled(&ctx_video, "Detener", "", Command::VideoStop, has_video),
        sep(),
        item_enabled(
            &ctx_video,
            "Exportar GIF animado",
            "",
            Command::VideoExportGif,
            has_video,
        ),
        item_enabled(
            &ctx_video,
            "Exportar vídeo WebM",
            "",
            Command::VideoExportWebm,
            has_video,
        ),
    ];

    let ctx_anim = ctx.clone();
    let anim_items = vec![
        item(
            &ctx_anim,
            "Nuevo proyecto de animación",
            "",
            Command::AnimStart,
        ),
        item(&ctx_anim, "Cargar demo", "", Command::AnimDemo),
        item(
            &ctx_anim,
            "Objeto desde la selección",
            "",
            Command::AnimFromSelection,
        ),
        item(
            &ctx_anim,
            "Imagen actual como objeto",
            "",
            Command::AnimFromDocument,
        ),
        sep(),
        item_enabled(
            &ctx_anim,
            "Reproducir / Pausar",
            "",
            Command::AnimPlayPause,
            has_anim,
        ),
        item_enabled(&ctx_anim, "Detener", "", Command::AnimStop, has_anim),
        item_enabled(
            &ctx_anim,
            "Cerrar animación",
            "",
            Command::AnimExit,
            has_anim,
        ),
        sep(),
        item_enabled(
            &ctx_anim,
            "Quitar keyframe actual",
            "",
            Command::AnimRemoveKey,
            has_anim,
        ),
        check_item(&ctx_anim, "Onion skin", "", Command::ToggleOnion, |ed| {
            ed.view.onion
        }),
        sep(),
        item_enabled(
            &ctx_anim,
            "Exportar GIF animado",
            "",
            Command::AnimExportGif,
            has_anim,
        ),
        item_enabled(
            &ctx_anim,
            "Exportar WebM (animación)",
            "",
            Command::AnimExportWebm,
            has_anim,
        ),
    ];

    let ctx_help = ctx.clone();
    let help_items = vec![
        item(&ctx_help, "Atajos de teclado", "F1", Command::Shortcuts),
        item(&ctx_help, "Acerca de ASCII Studio", "", Command::About),
    ];

    let menu_files = menu_root("Archivo", open, file_items);
    let menu_edit = menu_root("Edición", open, edit_items);
    let menu_image = menu_root("Imagen", open, image_items);
    let menu_layer = menu_root("Capa", open, layer_items);
    let menu_sel = menu_root("Selección", open, sel_items);
    let menu_view = menu_root("Ver", open, view_items);
    let menu_video = menu_root("Vídeo", open, video_items);
    let menu_anim = menu_root("Animación", open, anim_items);
    let menu_help = menu_root("Ayuda", open, help_items);

    let ctx_doc = ctx.clone();
    let doc_label = move || {
        let _ = ctx_doc.ver.get();
        ctx_doc.read(|ed| {
            let kind = if ed.anim.is_some() {
                "animación"
            } else if ed.video.is_some() {
                "vídeo"
            } else if ed.source.is_some() {
                "imagen"
            } else {
                "lienzo"
            };
            format!(
                "{} · {}×{} · {}",
                ed.doc.name, ed.doc.width, ed.doc.height, kind
            )
        })
    };

    view! {
        <header class="menubar" on:mouseleave=move |_| {
            open.set(None);
            ctx_leave.with(|ed| ed.menu_open = false);
        }>
            <div class="brand">
                <span class="brand-mark">{icon("sparkles")}</span>
                <span class="brand-name">"ASCII STUDIO"</span>
                <span class="brand-ver">{concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"))}</span>
            </div>
            <nav class="menus" role="menubar" aria-label="Menú principal">
                {menu_files}
                {menu_edit}
                {menu_image}
                {menu_layer}
                {menu_sel}
                {menu_view}
                {menu_video}
                {menu_anim}
                {menu_help}
            </nav>
            <div class="menubar-right">
                <span class="doc-tag">{doc_label}</span>
                <span class="chip">"WASM · CANVAS2D"</span>
            </div>
        </header>
    }
}
