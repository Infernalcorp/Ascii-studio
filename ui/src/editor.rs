//! Estado central del editor. Vive detrás de `Rc<RefCell<...>>` y la UI se
//! suscribe a un contador de versión para repintarse.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::*;
use wasm_bindgen::JsCast;
use web_sys::ImageData;

use crate::anim::{AnimAsset, AnimDoc, AnimObject, Key};
use crate::engine::{
    self, charset_chars, convert_image, ConvertMode, Dither, GlyphSet, ImportSettings, CHARSETS,
    PALETTES,
};
use crate::model::{Blend, Cell, Doc, History, Rgb, Selection, BLACK, WHITE};
use crate::scene::{self, Transform};
use crate::tools::{Tool, ToolOptions};
use crate::video::VideoClip;
use crate::video_edit::Timeline;

pub const BASE_CW: f32 = 8.0;
pub const BASE_CH: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTab {
    Layers,
    Adjust,
    History,
    Anim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectMode {
    Replace,
    Add,
    Subtract,
    Intersect,
}

impl SelectMode {
    pub fn label(self) -> &'static str {
        match self {
            SelectMode::Replace => "Reemplazar",
            SelectMode::Add => "Añadir",
            SelectMode::Subtract => "Restar",
            SelectMode::Intersect => "Intersecar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    None,
    Import,
    NewDoc,
    CanvasSize,
    About,
    Shortcuts,
    ConfirmNew,
    CloseConfirm,
    HtmlCode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragKind {
    Pan,
    Pencil,
    Eraser,
    Shape,
    SelectRect,
    Lasso,
    Move,
    Gradient,
    Eyedropper,
    AnimMove,
}

pub struct Drag {
    pub kind: DragKind,
    pub start: (i32, i32),
    pub last: (i32, i32),
    pub start_pan: (f32, f32),
    pub start_screen: (f32, f32),
    pub lasso: Vec<(i32, i32)>,
    pub layer_snapshot: Option<Vec<Cell>>,
    pub move_mask: Option<Vec<u8>>,
    pub object: Option<usize>,
    pub obj_start: (i32, i32),
    pub recorded: bool,
    pub shift: bool,
    pub alt: bool,
    pub base_mask: Option<Vec<u8>>,
}

pub struct SourceImage {
    pub data: ImageData,
    pub name: String,
}

pub struct Clipboard {
    pub cells: Vec<Cell>,
    pub width: usize,
    pub height: usize,
    pub x: usize,
    pub y: usize,
}

#[derive(Clone)]
pub struct ViewState {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub show_ants: bool,
    pub checker: bool,
    pub show_border: bool,
    pub onion: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            show_grid: false,
            show_rulers: true,
            show_ants: true,
            checker: false,
            show_border: true,
            onion: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolboxState {
    pub floating: bool,
    pub x: f32,
    pub y: f32,
    pub expanded: bool,
    pub reorder: bool,
}

impl Default for ToolboxState {
    fn default() -> Self {
        Self {
            floating: false,
            x: 72.0,
            y: 132.0,
            expanded: false,
            reorder: false,
        }
    }
}

pub struct TimelineDrag {
    pub object: usize,
    pub key: usize,
    pub left: f32,
    pub width: f32,
    pub frame: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineUiDragKind {
    Move,
    TrimStart,
    TrimEnd,
    Playhead,
}

pub struct TimelineUiDrag {
    pub kind: TimelineUiDragKind,
    pub clip: Option<usize>,
    pub start_x: f32,
    pub left: f32,
    pub top: f32,
    pub zoom: f32,
    pub orig_start: usize,
    pub orig_in: usize,
    pub orig_len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerDrag {
    Sv,
    Hue,
}

pub struct ColorPicker {
    pub label: String,
    pub set: fn(&mut Editor, Rgb),
    pub rgb: Rgb,
    pub h: f32,
    pub s: f32,
    pub v: f32,
    /// Tipo de arrastre y rectángulo del control (left, top, width, height).
    pub drag: Option<(PickerDrag, f32, f32, f32, f32)>,
}

pub struct Editor {
    pub doc: Doc,
    pub selection: Selection,
    pub history: History,
    pub tool: Tool,
    pub tool_order: Vec<Tool>,
    pub toolbox: ToolboxState,
    pub toolbox_drag: Option<(f32, f32)>,
    pub menu_open: bool,
    pub timeline_drag: Option<TimelineDrag>,
    pub picker: Option<ColorPicker>,
    pub anim_history: Vec<(String, AnimDoc)>,
    pub anim_future: Vec<(String, AnimDoc)>,
    pub opts: ToolOptions,
    pub view: ViewState,
    pub glyphs: GlyphSet,
    pub chars: Vec<char>,
    pub import: ImportSettings,
    pub source: Option<SourceImage>,
    pub clipboard: Option<Clipboard>,
    pub drag: Option<Drag>,
    pub hover: Option<(usize, usize)>,
    pub status: String,
    pub modal: Modal,
    pub panel: PanelTab,
    pub ant: u32,
    pub pending_import_new: bool,
    pub show_welcome: bool,
    /// Menú contextual de formas (posición relativa a la mesa de trabajo).
    pub shape_menu: Option<(f32, f32)>,
    /// Firma del documento en el último guardado/abertura de proyecto.
    pub saved_marker: u64,
    /// Código HTML de la última exportación para revisarlo en un modal.
    pub html_preview: String,
    pub autosaved: bool,
    pub panning_space: bool,
    pub export_scale: u32,
    pub export_transparent: bool,
    pub video: Option<VideoClip>,
    pub video_frame: usize,
    pub video_playing: bool,
    pub video_loop: bool,
    pub video_speed: f32,
    pub video_fps: f64,
    pub video_fast: bool,
    pub video_play_token: u64,
    pub timeline: Option<Timeline>,
    pub timeline_sel: Option<usize>,
    pub timeline_zoom: f32,
    pub timeline_ui_drag: Option<TimelineUiDrag>,
    pub anim: Option<AnimDoc>,
    pub anim_frame: usize,
    pub anim_playing: bool,
    pub anim_loop: bool,
    pub anim_speed: f32,
    pub anim_play_token: u64,
    pub anim_sel_obj: Option<usize>,
    pub anim_assets: Vec<AnimAsset>,
}

impl Editor {
    pub fn new() -> Self {
        let chars = CHARSETS[0].chars();
        let glyphs = GlyphSet::build(&chars);
        let mut ed = Self {
            doc: Doc::new(120, 70),
            selection: Selection::new(120, 70),
            history: History::new(),
            tool: Tool::Pencil,
            tool_order: Tool::ALL.to_vec(),
            toolbox: ToolboxState::default(),
            toolbox_drag: None,
            menu_open: false,
            timeline_drag: None,
            picker: None,
            anim_history: Vec::new(),
            anim_future: Vec::new(),
            opts: ToolOptions::default(),
            view: ViewState::default(),
            glyphs,
            chars,
            import: ImportSettings::default(),
            source: None,
            clipboard: None,
            drag: None,
            hover: None,
            status: "Listo. Arrastra una imagen o usa Archivo → Abrir imagen.".into(),
            modal: Modal::None,
            panel: PanelTab::Layers,
            ant: 0,
            pending_import_new: true,
            show_welcome: true,
            shape_menu: None,
            saved_marker: 0,
            html_preview: String::new(),
            autosaved: false,
            panning_space: false,
            export_scale: 2,
            export_transparent: false,
            video: None,
            video_frame: 0,
            video_playing: false,
            video_loop: true,
            video_speed: 1.0,
            video_fps: 10.0,
            video_fast: true,
            video_play_token: 0,
            timeline: None,
            timeline_sel: None,
            timeline_zoom: 8.0,
            timeline_ui_drag: None,
            anim: None,
            anim_frame: 0,
            anim_playing: false,
            anim_loop: true,
            anim_speed: 1.0,
            anim_play_token: 0,
            anim_sel_obj: None,
            anim_assets: crate::anim::builtin_assets(),
        };
        ed.seed_welcome();
        ed.load_prefs();
        ed
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    /// Recupera la posición de la caja de herramientas y el orden de iconos.
    fn load_prefs(&mut self) {
        let Some(storage) = Self::storage() else {
            return;
        };
        if let Some(raw) = storage.get_item("ascii.toolbox").ok().flatten() {
            let parts: Vec<&str> = raw.split(',').collect();
            if parts.len() >= 4 {
                if let (Ok(floating), Ok(x), Ok(y), Ok(expanded)) = (
                    parts[0].parse::<bool>(),
                    parts[1].parse::<f32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<bool>(),
                ) {
                    self.toolbox = ToolboxState {
                        floating,
                        x,
                        y,
                        expanded,
                        reorder: parts
                            .get(4)
                            .and_then(|value| value.parse::<bool>().ok())
                            .unwrap_or(false),
                    };
                }
            }
            if let Some(window) = web_sys::window() {
                let w = window
                    .inner_width()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1200.0) as f32;
                let h = window
                    .inner_height()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(800.0) as f32;
                self.toolbox.x = self.toolbox.x.clamp(0.0, (w - 60.0).max(0.0));
                self.toolbox.y = self.toolbox.y.clamp(0.0, (h - 80.0).max(0.0));
            }
        }
        if let Some(raw) = storage.get_item("ascii.toolorder").ok().flatten() {
            let indices: Vec<usize> = raw
                .split(',')
                .filter_map(|part| part.trim().parse::<usize>().ok())
                .collect();
            let mut order: Vec<Tool> = indices
                .into_iter()
                .filter_map(|index| Tool::ALL.get(index).copied())
                .collect();
            for tool in Tool::ALL {
                if !order.contains(&tool) {
                    order.push(tool);
                }
            }
            if order.len() == Tool::ALL.len() {
                self.tool_order = order;
            }
        }
    }

    pub fn persist_toolbox(&self) {
        let Some(storage) = Self::storage() else {
            return;
        };
        let state = format!(
            "{},{},{},{},{}",
            self.toolbox.floating,
            self.toolbox.x,
            self.toolbox.y,
            self.toolbox.expanded,
            self.toolbox.reorder
        );
        let _ = storage.set_item("ascii.toolbox", &state);
        let order: Vec<String> = self
            .tool_order
            .iter()
            .map(|tool| {
                Tool::ALL
                    .iter()
                    .position(|candidate| candidate == tool)
                    .unwrap_or(0)
                    .to_string()
            })
            .collect();
        let _ = storage.set_item("ascii.toolorder", &order.join(","));
    }

    pub fn reorder_tool(&mut self, from: usize, to: usize) {
        if from >= self.tool_order.len() || to >= self.tool_order.len() || from == to {
            return;
        }
        let tool = self.tool_order.remove(from);
        self.tool_order.insert(to, tool);
        self.persist_toolbox();
        self.status = "Herramientas reordenadas".into();
    }

    /// Arranca el arrastre de la caja de herramientas desde un punto de pantalla.
    /// `left`/`top` son la posición real actual del panel (acoplado o flotante).
    pub fn start_toolbox_drag(&mut self, pointer: (f32, f32), left: f32, top: f32) {
        self.toolbox.x = left;
        self.toolbox.y = top;
        self.toolbox_drag = Some((pointer.0 - left, pointer.1 - top));
    }

    /// Firma barata del documento para detectar cambios sin guardar.
    pub fn doc_signature(&self) -> u64 {
        let mut hash = 1_469_598_103_934_665_603u64;
        let mut feed = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(1_099_511_628_211);
        };
        feed(self.doc.width as u64);
        feed(self.doc.height as u64);
        feed(self.doc.layers.len() as u64);
        for layer in &self.doc.layers {
            feed(layer.visible as u64);
            feed(layer.locked as u64);
            feed(layer.opacity.to_bits() as u64);
            for cell in &layer.cells {
                feed(cell.ch as u64);
                feed(u32::from(cell.a) as u64);
                feed(u32::from(cell.ba) as u64);
                feed(
                    (u32::from(cell.fg[0])
                        | u32::from(cell.fg[1]) << 8
                        | u32::from(cell.fg[2]) << 16) as u64,
                );
                feed(
                    (u32::from(cell.bg[0])
                        | u32::from(cell.bg[1]) << 8
                        | u32::from(cell.bg[2]) << 16) as u64,
                );
            }
        }
        hash
    }

    pub fn mark_saved(&mut self) {
        self.saved_marker = self.doc_signature();
    }

    pub fn is_dirty(&self) -> bool {
        self.doc_signature() != self.saved_marker
    }

    pub fn seed_welcome(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let palette = &PALETTES[0];
        let chars = self.chars.clone();
        if let Some(layer) = self.doc.active_layer_mut() {
            for y in 0..h {
                for x in 0..w {
                    let fx = x as f32 / w as f32;
                    let fy = y as f32 / h as f32;
                    let v = (fx * 5.2).sin() * (fy * 4.1).cos()
                        + ((fx - 0.5).powi(2) + (fy - 0.5).powi(2)).sqrt() * -2.6
                        + 0.8;
                    let tone = ((v + 1.0) / 2.0).clamp(0.0, 1.0);
                    let idx =
                        ((tone * (chars.len() - 1) as f32).round() as usize).min(chars.len() - 1);
                    let fg = engine::lerp_color(palette.colors[3], palette.colors[1], tone);
                    layer.set(
                        x,
                        y,
                        w,
                        Cell {
                            ch: chars[idx],
                            fg,
                            bg: BLACK,
                            a: 255,
                            ba: 0,
                        },
                    );
                }
            }
        }
    }

    pub fn record(&mut self, label: &str) {
        self.history.record(label, &self.doc, &self.selection);
    }

    pub fn undo(&mut self) -> bool {
        if self.anim.is_some() {
            return self.anim_undo();
        }
        if let Some(label) = self.history.undo(&mut self.doc, &mut self.selection) {
            self.status = format!("Deshecho: {label}");
            true
        } else {
            self.status = "No hay nada que deshacer".into();
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.anim.is_some() {
            return self.anim_redo();
        }
        if let Some(label) = self.history.redo(&mut self.doc, &mut self.selection) {
            self.status = format!("Rehecho: {label}");
            true
        } else {
            self.status = "No hay nada que rehacer".into();
            false
        }
    }

    pub fn anim_record(&mut self, label: &str) {
        let Some(anim) = self.anim.as_ref() else {
            return;
        };
        self.anim_history.push((label.to_string(), anim.clone()));
        if self.anim_history.len() > 24 {
            self.anim_history.remove(0);
        }
        self.anim_future.clear();
    }

    fn anim_undo(&mut self) -> bool {
        let Some((label, previous)) = self.anim_history.pop() else {
            self.status = "No hay nada que deshacer en la animación".into();
            return false;
        };
        if let Some(current) = self.anim.take() {
            self.anim_future.push((label.clone(), current));
        }
        self.anim = Some(previous);
        let frame = self.anim_frame.min(self.anim_len().saturating_sub(1));
        self.apply_anim_frame(frame);
        self.status = format!("Deshecho: {label}");
        true
    }

    fn anim_redo(&mut self) -> bool {
        let Some((label, next)) = self.anim_future.pop() else {
            self.status = "No hay nada que rehacer en la animación".into();
            return false;
        };
        if let Some(current) = self.anim.take() {
            self.anim_history.push((label.clone(), current));
        }
        self.anim = Some(next);
        let frame = self.anim_frame.min(self.anim_len().saturating_sub(1));
        self.apply_anim_frame(frame);
        self.status = format!("Rehecho: {label}");
        true
    }

    pub fn rebuild_glyphs(&mut self) {
        self.chars = charset_chars(&self.import);
        self.glyphs = GlyphSet::build(&self.chars);
        if self.opts.ch == ' ' || !self.chars.contains(&self.opts.ch) {
            self.opts.ch = self.chars.last().copied().unwrap_or('#');
        }
    }

    pub fn set_charset(&mut self, index: usize) {
        self.import.charset = index;
        self.rebuild_glyphs();
    }

    pub fn fit_view(&mut self, canvas_w: f32, canvas_h: f32) {
        if canvas_w < 20.0 || canvas_h < 20.0 {
            return;
        }
        let doc_w = self.doc.width as f32 * BASE_CW;
        let doc_h = self.doc.height as f32 * BASE_CH;
        let margin = 72.0;
        let zoom = ((canvas_w - margin) / doc_w).min((canvas_h - margin) / doc_h);
        self.view.zoom = zoom.clamp(0.05, 32.0);
        self.center_view(canvas_w, canvas_h);
    }

    pub fn center_view(&mut self, canvas_w: f32, canvas_h: f32) {
        let doc_w = self.doc.width as f32 * BASE_CW * self.view.zoom;
        let doc_h = self.doc.height as f32 * BASE_CH * self.view.zoom;
        self.view.pan_x = (canvas_w - doc_w) / 2.0;
        self.view.pan_y = (canvas_h - doc_h) / 2.0;
    }

    pub fn zoom_at(&mut self, factor: f32, sx: f32, sy: f32) {
        let old = self.view.zoom;
        let new = (old * factor).clamp(0.05, 40.0);
        if (new - old).abs() < f32::EPSILON {
            return;
        }
        let wx = (sx - self.view.pan_x) / old;
        let wy = (sy - self.view.pan_y) / old;
        self.view.zoom = new;
        self.view.pan_x = sx - wx * new;
        self.view.pan_y = sy - wy * new;
    }

    pub fn screen_to_cell(&self, sx: f32, sy: f32) -> (i32, i32) {
        let cw = BASE_CW * self.view.zoom;
        let ch = BASE_CH * self.view.zoom;
        let x = ((sx - self.view.pan_x) / cw).floor() as i32;
        let y = ((sy - self.view.pan_y) / ch).floor() as i32;
        (x, y)
    }

    pub fn cell_to_screen(&self, x: usize, y: usize) -> (f32, f32) {
        (
            self.view.pan_x + x as f32 * BASE_CW * self.view.zoom,
            self.view.pan_y + y as f32 * BASE_CH * self.view.zoom,
        )
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.doc.width && (y as usize) < self.doc.height
    }

    pub fn commit_mask(&mut self, incoming: Vec<u8>, mode: SelectMode) {
        let w = self.doc.width;
        let h = self.doc.height;
        if self.selection.mask.len() != w * h {
            self.selection.reset(w, h);
        }
        match mode {
            SelectMode::Replace => self.selection.mask = incoming,
            SelectMode::Add => {
                for (a, b) in self.selection.mask.iter_mut().zip(incoming.iter()) {
                    *a = (*a).max(*b);
                }
            }
            SelectMode::Subtract => {
                for (a, b) in self.selection.mask.iter_mut().zip(incoming.iter()) {
                    if *b > 0 {
                        *a = 0;
                    }
                }
            }
            SelectMode::Intersect => {
                for (a, b) in self.selection.mask.iter_mut().zip(incoming.iter()) {
                    *a = (*a).min(*b);
                }
            }
        }
        self.selection.active = self.selection.mask.iter().any(|v| *v > 0);
        let n = self.selection.mask.iter().filter(|v| **v > 0).count();
        self.status = format!("Selección: {n} celdas");
    }

    pub fn select_all(&mut self) {
        self.selection.select_all();
        self.status = "Todo seleccionado".into();
    }

    pub fn deselect(&mut self) {
        self.selection.clear();
        self.status = "Selección eliminada".into();
    }

    pub fn set_source(&mut self, data: ImageData, name: String) {
        self.source = Some(SourceImage { data, name });
        self.import.mode = ConvertMode::Shape;
        self.modal = Modal::Import;
        self.pending_import_new = self.doc.layers.len() == 1
            && self
                .doc
                .active_layer()
                .map(|l| l.cells.iter().all(|c| c.a == 0))
                .unwrap_or(false);
    }

    pub fn import_source(&mut self, as_new: bool) -> Result<(), String> {
        let source = self.source.as_ref().ok_or("No hay imagen cargada")?;
        let glyphs = GlyphSet::build(&charset_chars(&self.import));
        let converted = convert_image(&source.data, &self.import, &glyphs, self.doc.aspect);
        if converted.cells.is_empty() {
            return Err("La imagen no tiene tamaño".into());
        }
        self.glyphs = glyphs;
        self.chars = self.glyphs.chars.clone();
        let base_name = source
            .name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("imagen")
            .split('.')
            .next()
            .unwrap_or("imagen")
            .to_string();

        if as_new {
            self.record("Importar imagen");
            let mut doc = Doc::new(converted.cols, converted.rows);
            doc.name = base_name.clone();
            doc.bg = self.import.bg;
            if let Some(layer) = doc.active_layer_mut() {
                layer.name = "Imagen".into();
                layer.cells = converted.cells;
            }
            self.doc = doc;
            self.selection.reset(self.doc.width, self.doc.height);
        } else {
            self.record("Colocar imagen");
            if self.doc.width != converted.cols || self.doc.height != converted.rows {
                self.doc.resize(converted.cols, converted.rows);
                self.selection.reset(self.doc.width, self.doc.height);
            }
            let index = self.doc.add_layer("Imagen");
            if let Some(layer) = self.doc.layers.get_mut(index) {
                layer.cells = converted.cells;
            }
        }
        self.modal = Modal::None;
        self.show_welcome = false;
        self.anim = None;
        self.anim_playing = false;
        self.anim_sel_obj = None;
        self.status = if converted.removed > 0 {
            format!(
                "Importado {}x{} celdas · fondo eliminado en {} celdas",
                converted.cols, converted.rows, converted.removed
            )
        } else {
            format!("Importado {}x{} celdas", converted.cols, converted.rows)
        };
        Ok(())
    }

    pub fn reconvert(&mut self) -> Result<(), String> {
        self.import_source(false)
    }

    pub fn video_len(&self) -> usize {
        self.timeline
            .as_ref()
            .map(Timeline::len)
            .unwrap_or_else(|| self.video.as_ref().map(|v| v.frames.len()).unwrap_or(0))
    }

    /// Sustituye el documento por el vídeo importado y muestra su primer frame.
    pub fn load_video_clip(&mut self, clip: VideoClip) {
        let name = clip.name.clone();
        let cols = clip.cols.max(4);
        let rows = clip.rows.max(4);
        let source_frames = clip.frames.len();
        self.video = Some(clip);
        self.video_frame = 0;
        self.video_playing = false;
        self.video_play_token = self.video_play_token.wrapping_add(1);
        self.anim = None;
        self.anim_playing = false;
        self.anim_sel_obj = None;
        self.timeline = Some(Timeline::new(&name, source_frames));
        self.timeline_sel = Some(0);
        self.timeline_zoom = 8.0;
        self.timeline_ui_drag = None;
        self.doc = Doc::new(cols, rows);
        self.doc.name = name;
        self.doc.bg = self.import.bg;
        if let Some(layer) = self.doc.active_layer_mut() {
            layer.name = "Vídeo".into();
        }
        self.history = History::new();
        self.selection.reset(self.doc.width, self.doc.height);
        self.show_welcome = false;
        self.modal = Modal::None;
        self.apply_video_frame(0);
        let frames = self.video_len();
        self.status = format!(
            "Vídeo cargado: {} fotogramas · {}×{} celdas",
            frames, self.doc.width, self.doc.height
        );
    }

    /// Celdas que produce el timeline en una posición (huecos = vacío).
    /// Compone las pistas de abajo arriba: cada clip aporta su transformación,
    /// máscara, efecto y fondo.
    pub fn video_cells_at(&self, position: usize) -> Option<(Vec<Cell>, usize, usize)> {
        let video = self.video.as_ref()?;
        let (cols, rows) = (video.cols, video.rows);
        let mut canvas = vec![Cell::default(); cols * rows];
        let Some(timeline) = self.timeline.as_ref() else {
            return Some((canvas, cols, rows));
        };
        for index in timeline.clips_at(position) {
            let Some(clip) = timeline.clips.get(index) else {
                continue;
            };
            let relative = position - clip.start;
            let mut layer = match &clip.source {
                crate::video_edit::ClipSource::Video => {
                    let source = clip.source_in + relative;
                    match video.frames.get(source) {
                        Some(cells) => cells.clone(),
                        None => vec![Cell::default(); cols * rows],
                    }
                }
                crate::video_edit::ClipSource::Text(text) => {
                    crate::video_edit::text_cells(text, cols, rows)
                }
                crate::video_edit::ClipSource::Solid(color) => {
                    crate::video_edit::solid_cells(*color, cols, rows)
                }
            };
            let transform = clip.transform_at(relative);
            if !transform.is_identity() {
                layer = scene::transform_cells(&layer, cols, rows, &transform);
            }
            if clip.effect.is_active() {
                let scale = clip.effect.scale_at(relative);
                if (scale - 1.0).abs() > 0.001 {
                    let extra = crate::scene::Transform {
                        scale_x: scale,
                        scale_y: scale,
                        ..Default::default()
                    };
                    layer = scene::transform_cells(&layer, cols, rows, &extra);
                }
                let alpha = clip.effect.alpha_at(relative).clamp(0.0, 1.0);
                let dissolve = clip.effect.dissolve_at(relative);
                for y in 0..rows {
                    for x in 0..cols {
                        let cell = &mut layer[y * cols + x];
                        if dissolve > 0.001
                            && crate::video_edit::dissolve_noise(x, y, clip.effect.seed) < dissolve
                        {
                            cell.clear();
                            continue;
                        }
                        if alpha < 0.999 {
                            cell.a = (cell.a as f32 * alpha).round() as u8;
                        }
                    }
                }
            }
            if clip.mask.enabled {
                for y in 0..rows {
                    for x in 0..cols {
                        let alpha = clip.mask.alpha_at(x, y, cols, rows);
                        let cell = &mut layer[y * cols + x];
                        if alpha <= 0.001 {
                            cell.clear();
                        } else if alpha < 0.999 {
                            cell.a = (cell.a as f32 * alpha).round() as u8;
                        }
                    }
                }
            }
            if let Some(color) = clip.bg {
                let mut opaque = vec![
                    Cell {
                        ch: ' ',
                        fg: color,
                        bg: color,
                        a: 0,
                        ba: 255,
                    };
                    cols * rows
                ];
                for (slot, cell) in opaque.iter_mut().zip(layer.iter()) {
                    if cell.a > 0 {
                        let mut overlay = *cell;
                        overlay.bg = color;
                        overlay.ba = 255;
                        *slot = overlay;
                    }
                }
                layer = opaque;
            }
            for (dst, src) in canvas.iter_mut().zip(layer.iter()) {
                if src.a > 0 || src.ba > 0 {
                    *dst = *src;
                }
            }
        }
        Some((canvas, cols, rows))
    }

    /// Copia la composición del timeline en `index` al documento activo.
    pub fn apply_video_frame(&mut self, index: usize) {
        if self.video.is_none() {
            return;
        }
        let len = self.video_len();
        if len == 0 {
            return;
        }
        let index = index.min(len.saturating_sub(1));
        let Some((cells, cols, rows)) = self.video_cells_at(index) else {
            return;
        };
        if self.doc.width != cols || self.doc.height != rows {
            self.doc.resize(cols, rows);
            self.selection.reset(cols, rows);
        }
        if self.doc.layers.is_empty() {
            self.doc.add_layer("Vídeo");
        }
        if let Some(layer) = self.doc.active_layer_mut() {
            layer.cells = cells;
        }
        self.video_frame = index;
    }

    // ---- Transformación de clips -------------------------------------

    pub fn clip_relative_frame(&self, index: usize) -> Option<usize> {
        let timeline = self.timeline.as_ref()?;
        let clip = timeline.clips.get(index)?;
        Some(
            self.video_frame
                .saturating_sub(clip.start)
                .min(clip.length.saturating_sub(1)),
        )
    }

    pub fn clip_transform(&self, index: usize) -> Option<Transform> {
        let relative = self.clip_relative_frame(index)?;
        self.timeline
            .as_ref()?
            .clips
            .get(index)
            .map(|clip| clip.transform_at(relative))
    }

    pub fn clip_has_transform_key(&self, index: usize) -> bool {
        let Some(relative) = self.clip_relative_frame(index) else {
            return false;
        };
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .map(|clip| clip.has_transform_key(relative))
            .unwrap_or(false)
    }

    pub fn clip_transform_key_count(&self, index: usize) -> usize {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .map(|clip| clip.transform.len())
            .unwrap_or(0)
    }

    pub fn clip_set_transform(&mut self, index: usize, f: impl FnOnce(&mut Transform)) {
        let Some(relative) = self.clip_relative_frame(index) else {
            return;
        };
        let Some(mut transform) = self.clip_transform(index) else {
            return;
        };
        f(&mut transform);
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            clip.set_transform_key(relative, transform);
        }
        let frame = self.video_frame;
        self.apply_video_frame(frame);
        self.status = format!("Transformación · frame {relative}");
    }

    pub fn clip_add_transform_key(&mut self, index: usize) {
        let Some(relative) = self.clip_relative_frame(index) else {
            return;
        };
        let Some(transform) = self.clip_transform(index) else {
            return;
        };
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            clip.set_transform_key(relative, transform);
        }
        self.status = format!("Keyframe de transformación en el frame {relative}");
    }

    pub fn clip_remove_transform_key(&mut self, index: usize) {
        let Some(relative) = self.clip_relative_frame(index) else {
            return;
        };
        let removed = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
            .map(|clip| clip.remove_transform_key(relative))
            .unwrap_or(false);
        if removed {
            let frame = self.video_frame;
            self.apply_video_frame(frame);
            self.status = "Keyframe de transformación eliminado".into();
        } else {
            self.status = "No hay keyframe en este fotograma".into();
        }
    }

    pub fn clip_mask(&self, index: usize) -> Option<crate::video_edit::ClipMask> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .map(|clip| clip.mask)
    }

    pub fn clip_set_mask(
        &mut self,
        index: usize,
        f: impl FnOnce(&mut crate::video_edit::ClipMask),
    ) {
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            f(&mut clip.mask);
        }
        let frame = self.video_frame;
        self.apply_video_frame(frame);
    }

    pub fn clip_bg(&self, index: usize) -> Option<Rgb> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .and_then(|clip| clip.bg)
    }

    pub fn clip_set_bg(&mut self, index: usize, color: Option<Rgb>) {
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            clip.bg = color;
        }
        let frame = self.video_frame;
        self.apply_video_frame(frame);
        self.status = match color {
            Some(_) => "Fondo sólido aplicado".into(),
            None => "Fondo sólido desactivado".into(),
        };
    }

    pub fn clip_effect(&self, index: usize) -> Option<crate::video_edit::ClipEffect> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .map(|clip| clip.effect)
    }

    pub fn clip_set_effect(
        &mut self,
        index: usize,
        f: impl FnOnce(&mut crate::video_edit::ClipEffect),
    ) {
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            f(&mut clip.effect);
        }
        let frame = self.video_frame;
        self.apply_video_frame(frame);
        let label = self
            .clip_effect(index)
            .map(|effect| effect.kind.label())
            .unwrap_or("Sin efecto");
        self.status = format!("Efecto: {label}");
    }

    pub fn timeline_add_track(&mut self) -> usize {
        let Some(timeline) = self.timeline.as_mut() else {
            return 0;
        };
        let track = timeline.add_track();
        self.status = format!("Pista {} añadida", track + 1);
        track
    }

    pub fn clip_track(&self, index: usize) -> Option<usize> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .map(|clip| clip.track)
    }

    pub fn clip_set_track(&mut self, index: usize, track: usize) {
        let changed = self
            .timeline
            .as_mut()
            .map(|timeline| timeline.set_clip_track(index, track))
            .unwrap_or(false);
        if changed {
            let frame = self.video_frame;
            self.apply_video_frame(frame);
            self.status = format!("Clip movido a la pista {}", track + 1);
        }
    }

    fn overlay_track(&mut self, start: usize, length: usize) -> usize {
        let Some(timeline) = self.timeline.as_ref() else {
            return 0;
        };
        let top = timeline.tracks.saturating_sub(1);
        let end = start + length;
        let occupied = timeline
            .clips
            .iter()
            .any(|clip| clip.track == top && clip.start < end && clip.end() > start);
        if occupied && timeline.tracks < 8 {
            self.timeline
                .as_mut()
                .map(|timeline| timeline.add_track())
                .unwrap_or(top)
        } else {
            top
        }
    }

    pub fn timeline_add_text(&mut self) -> bool {
        if self.timeline.is_none() {
            self.status = "Abre un vídeo antes de añadir capas".into();
            return false;
        }
        let start = self.video_frame;
        let length = 30;
        let track = self.overlay_track(start, length);
        let index = self.timeline.as_mut().map(|timeline| {
            timeline.add_clip(
                "Texto".into(),
                crate::video_edit::ClipSource::Text(crate::video_edit::TextLayer::default()),
                start,
                length,
                track,
            )
        });
        if let Some(index) = index {
            self.timeline_sel = Some(index);
            let frame = self.video_frame;
            self.apply_video_frame(frame);
            self.status = "Capa de texto añadida".into();
            true
        } else {
            false
        }
    }

    pub fn timeline_add_solid(&mut self) -> bool {
        if self.timeline.is_none() {
            self.status = "Abre un vídeo antes de añadir capas".into();
            return false;
        }
        let start = self.video_frame;
        let length = 30;
        let track = self.overlay_track(start, length);
        let index = self.timeline.as_mut().map(|timeline| {
            timeline.add_clip(
                "Sólido".into(),
                crate::video_edit::ClipSource::Solid([40, 80, 200]),
                start,
                length,
                track,
            )
        });
        if let Some(index) = index {
            self.timeline_sel = Some(index);
            let frame = self.video_frame;
            self.apply_video_frame(frame);
            self.status = "Capa sólida añadida".into();
            true
        } else {
            false
        }
    }

    pub fn clip_source(&self, index: usize) -> Option<crate::video_edit::ClipSource> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
            .map(|clip| clip.source.clone())
    }

    pub fn clip_text(&self, index: usize) -> Option<crate::video_edit::TextLayer> {
        match self.clip_source(index)? {
            crate::video_edit::ClipSource::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn clip_set_text(
        &mut self,
        index: usize,
        f: impl FnOnce(&mut crate::video_edit::TextLayer),
    ) {
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            if let crate::video_edit::ClipSource::Text(text) = &mut clip.source {
                f(text);
            }
        }
        let frame = self.video_frame;
        self.apply_video_frame(frame);
        self.status = "Texto actualizado".into();
    }

    pub fn clip_solid(&self, index: usize) -> Option<Rgb> {
        match self.clip_source(index)? {
            crate::video_edit::ClipSource::Solid(color) => Some(color),
            _ => None,
        }
    }

    pub fn clip_set_solid(&mut self, index: usize, color: Rgb) {
        if let Some(clip) = self
            .timeline
            .as_mut()
            .and_then(|timeline| timeline.clips.get_mut(index))
        {
            if let crate::video_edit::ClipSource::Solid(current) = &mut clip.source {
                *current = color;
            }
        }
        let frame = self.video_frame;
        self.apply_video_frame(frame);
        self.status = "Color sólido actualizado".into();
    }

    // ---- Timeline de vídeo -------------------------------------------

    pub fn timeline_select(&mut self, index: usize) {
        self.timeline_sel = Some(index);
        if let Some(clip) = self
            .timeline
            .as_ref()
            .and_then(|timeline| timeline.clips.get(index))
        {
            self.status = format!("Clip: {} · {} frames", clip.name, clip.length);
        }
    }

    pub fn timeline_split(&mut self) -> bool {
        let position = self.video_frame;
        let Some(timeline) = self.timeline.as_mut() else {
            return false;
        };
        match timeline.split_at(position) {
            Some(index) => {
                self.timeline_sel = Some(index);
                self.status = format!("Clip dividido en el frame {position}");
                true
            }
            None => {
                self.status = "Coloca el cursor dentro de un clip para dividir".into();
                false
            }
        }
    }

    pub fn timeline_delete(&mut self) -> bool {
        let Some(index) = self.timeline_sel else {
            self.status = "Selecciona un clip para borrarlo".into();
            return false;
        };
        let Some(timeline) = self.timeline.as_mut() else {
            return false;
        };
        if !timeline.remove(index) {
            return false;
        }
        self.timeline_sel = None;
        let len = timeline.len();
        let frame = self.video_frame.min(len.saturating_sub(1));
        if timeline.is_empty() {
            self.video_frame = 0;
            let total = self.doc.width * self.doc.height;
            if let Some(layer) = self.doc.active_layer_mut() {
                layer.cells = vec![Cell::default(); total];
            }
        } else {
            self.apply_video_frame(frame);
        }
        self.status = "Clip eliminado".into();
        true
    }

    pub fn timeline_seek(&mut self, position: usize) {
        let len = self.video_len();
        if len == 0 {
            return;
        }
        self.pause_video();
        self.apply_video_frame(position.min(len.saturating_sub(1)));
    }

    pub fn timeline_drag_to(&mut self, pointer_x: f32, pointer_y: f32) {
        let Some(drag) = self.timeline_ui_drag.as_ref() else {
            return;
        };
        let (kind, clip_idx, start_x, left, top, zoom, orig_start, orig_in, orig_len) = (
            drag.kind,
            drag.clip,
            drag.start_x,
            drag.left,
            drag.top,
            drag.zoom.max(1.0),
            drag.orig_start,
            drag.orig_in,
            drag.orig_len,
        );
        if kind == TimelineUiDragKind::Playhead {
            let position = ((pointer_x - left) / zoom).round().max(0.0) as usize;
            let len = self.video_len();
            self.apply_video_frame(position.min(len.saturating_sub(1)));
            return;
        }
        let Some(index) = clip_idx else {
            return;
        };
        let delta = ((pointer_x - start_x) / zoom).round() as i32;
        let Some(timeline) = self.timeline.as_mut() else {
            return;
        };
        let snap = timeline.snap;
        let mut points: Vec<i32> = Vec::new();
        if snap {
            points.push(0);
            for (i, clip) in timeline.clips.iter().enumerate() {
                if i != index {
                    points.push(clip.start as i32);
                    points.push(clip.end() as i32);
                }
            }
        }
        let snap_to = |value: i32| -> i32 {
            if !snap {
                return value;
            }
            points
                .iter()
                .copied()
                .find(|point| (point - value).abs() <= 2)
                .unwrap_or(value)
        };
        if let Some(clip) = timeline.clips.get_mut(index) {
            match kind {
                TimelineUiDragKind::Move => {
                    let start = snap_to(orig_start as i32 + delta).max(0);
                    clip.start = start as usize;
                    let track = ((pointer_y - top) / crate::video_edit::TRACK_ROW_H)
                        .floor()
                        .max(0.0) as usize;
                    clip.track = track.min(timeline.tracks.saturating_sub(1));
                }
                TimelineUiDragKind::TrimStart => {
                    let snapped = snap_to(orig_start as i32 + delta);
                    let shift = (snapped - orig_start as i32)
                        .clamp(-(orig_in as i32), orig_len.saturating_sub(1) as i32);
                    clip.start = (orig_start as i32 + shift).max(0) as usize;
                    clip.source_in = (orig_in as i32 + shift).max(0) as usize;
                    clip.length = (orig_len as i32 - shift).max(1) as usize;
                }
                TimelineUiDragKind::TrimEnd => {
                    let max_len = clip.source_len.saturating_sub(orig_in).max(1) as i32;
                    let end = snap_to(orig_start as i32 + orig_len as i32 + delta);
                    let length = (end - orig_start as i32).clamp(1, max_len);
                    clip.length = length as usize;
                }
                TimelineUiDragKind::Playhead => {}
            }
        }
        let position = self.video_frame.min(self.video_len().saturating_sub(1));
        self.apply_video_frame(position);
    }

    pub fn timeline_end_drag(&mut self) {
        if self.timeline_ui_drag.take().is_some() {
            self.status = "Timeline actualizado".into();
        }
    }

    pub fn pause_video(&mut self) {
        self.video_playing = false;
        self.video_play_token = self.video_play_token.wrapping_add(1);
    }

    // ---- Animación ------------------------------------------------------

    pub fn anim_len(&self) -> usize {
        self.anim.as_ref().map(|a| a.len()).unwrap_or(0)
    }

    /// Sale del modo animación y vuelve al vídeo/documento cuando sea posible.
    pub fn anim_exit(&mut self) {
        if self.anim.is_none() {
            self.status = "No hay animación activa".into();
            return;
        }
        self.anim = None;
        self.anim_playing = false;
        self.anim_play_token = self.anim_play_token.wrapping_add(1);
        self.anim_sel_obj = None;
        if self.video.is_some() {
            let frame = self.video_frame;
            self.apply_video_frame(frame);
        }
        self.panel = PanelTab::Layers;
        self.status = "Animación cerrada".into();
    }

    /// Crea un proyecto de animación vacío con el tamaño del documento actual.
    /// Si ya hay una imagen, se conserva como objeto de fondo.
    pub fn anim_start(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let mut art = vec![vec![Cell::default(); w]; h];
        let mut any = false;
        for (y, row) in art.iter_mut().enumerate() {
            for (x, slot) in row.iter_mut().enumerate() {
                if let Some(c) = self.doc.composite(x, y) {
                    if c.a > 0 && c.ch != ' ' {
                        *slot = c;
                        any = true;
                    }
                }
            }
        }
        let mut anim = AnimDoc::new(w, h);
        anim.bg = self.import.bg;
        anim.name = self.doc.name.clone();
        if any {
            let mut object = AnimObject::new(0, "Fondo", art);
            object.set_key(Key::new(0, 0, 0));
            anim.add_object(object);
        }
        self.load_anim(anim);
        self.status = "Proyecto de animación creado".into();
    }

    pub fn load_anim(&mut self, mut anim: AnimDoc) {
        anim.cols = anim.cols.max(4);
        anim.rows = anim.rows.max(4);
        anim.frames = anim.frames.max(1);
        let (cols, rows, name) = (anim.cols, anim.rows, anim.name.clone());
        self.anim = Some(anim);
        self.anim_frame = 0;
        self.anim_playing = false;
        self.anim_play_token = self.anim_play_token.wrapping_add(1);
        self.anim_sel_obj = None;
        self.doc = Doc::new(cols, rows);
        self.doc.name = name;
        self.doc.bg = self.import.bg;
        if let Some(layer) = self.doc.active_layer_mut() {
            layer.name = "Animación".into();
        }
        self.history = History::new();
        self.anim_history.clear();
        self.anim_future.clear();
        self.timeline_drag = None;
        self.selection.reset(cols, rows);
        self.show_welcome = false;
        self.modal = Modal::None;
        self.panel = PanelTab::Anim;
        self.apply_anim_frame(0);
    }

    /// Escena de demostración con varios assets y movimiento: sirve para ver
    /// el efecto de glifos animados en un clic.
    pub fn anim_demo(&mut self) {
        let cols = self.doc.width.max(80);
        let rows = self.doc.height.max(40);
        let mut anim = AnimDoc::new(cols, rows);
        anim.name = "Demo Infernal".into();
        anim.fps = 12.0;
        anim.frames = 60;
        anim.bg = self.import.bg;
        let assets = self.anim_assets.clone();
        let place = |anim: &mut AnimDoc, id: &str, path: &[(usize, i32, i32)]| {
            let Some(asset) = assets.iter().find(|a| a.id == id) else {
                return;
            };
            let mut object = AnimObject::new(0, asset.name.clone(), asset.art.clone());
            object.glyph = asset.glyph.clone();
            if path.is_empty() {
                object.set_key(Key::new(0, 0, 0));
            } else {
                for (frame, x, y) in path {
                    object.set_key(Key::new(*frame, *x, *y));
                }
            }
            anim.add_object(object);
        };
        let right = cols as i32 - 14;
        let bottom = rows as i32 - 6;
        place(
            &mut anim,
            "spinner",
            &[(0, 6, 6), (30, cols as i32 / 2 - 5, 4), (59, right, 10)],
        );
        place(
            &mut anim,
            "rain",
            &[(0, 4, bottom - 8), (59, 4 + right / 2, bottom - 2)],
        );
        place(
            &mut anim,
            "fire",
            &[
                (0, cols as i32 / 2 - 6, rows as i32 / 2),
                (30, cols as i32 / 2 - 4, rows as i32 / 2 + 3),
                (59, cols as i32 / 2 - 6, rows as i32 / 2),
            ],
        );
        place(
            &mut anim,
            "star",
            &[
                (0, right, bottom - 10),
                (30, right - 8, bottom - 14),
                (59, right, bottom - 10),
            ],
        );
        place(&mut anim, "sparks", &[(0, 10, 4)]);
        place(&mut anim, "waves", &[(0, 6, bottom)]);
        self.load_anim(anim);
        self.anim_loop = true;
        self.status = "Demo cargada: pulsa Reproducir para ver los glifos animados".into();
    }

    /// Garantiza que hay un proyecto de animación (sin tocar el historial).
    pub fn ensure_anim(&mut self) {
        if self.anim.is_some() {
            return;
        }
        let mut anim = AnimDoc::new(self.doc.width, self.doc.height);
        anim.bg = self.import.bg;
        anim.name = self.doc.name.clone();
        self.anim = Some(anim);
        self.anim_frame = 0;
        self.anim_sel_obj = None;
        self.panel = PanelTab::Anim;
        self.normalize_doc_for_anim();
    }

    /// Deja el documento con una sola capa del tamaño del proyecto, para que la
    /// previsualización no mezcle restos de capas anteriores.
    fn normalize_doc_for_anim(&mut self) {
        let Some(anim) = self.anim.as_ref() else {
            return;
        };
        let (cols, rows, name) = (anim.cols, anim.rows, anim.name.clone());
        let mut doc = Doc::new(cols, rows);
        doc.name = name;
        doc.bg = self.import.bg;
        if let Some(layer) = doc.active_layer_mut() {
            layer.name = "Animación".into();
        }
        self.doc = doc;
        self.selection.reset(cols, rows);
    }

    /// Sincroniza el documento visible con el tamaño del proyecto.
    fn sync_anim_doc(&mut self) {
        let Some(anim) = self.anim.as_ref() else {
            return;
        };
        let (cols, rows, name) = (anim.cols, anim.rows, anim.name.clone());
        if self.doc.width != cols || self.doc.height != rows {
            self.doc.resize(cols, rows);
            self.selection.reset(cols, rows);
        }
        if self.doc.name != name {
            self.doc.name = name;
        }
        if self.doc.layers.is_empty() {
            self.doc.add_layer("Animación");
        }
    }

    /// Compone un fotograma de la animación y lo copia al documento activo.
    pub fn apply_anim_frame(&mut self, index: usize) {
        let Some(anim) = self.anim.as_ref() else {
            return;
        };
        let index = index.min(anim.len() - 1);
        let (cells, cols, rows) = (anim.compose(index), anim.cols, anim.rows);
        if self.doc.width != cols || self.doc.height != rows {
            self.doc.resize(cols, rows);
            self.selection.reset(cols, rows);
        }
        if self.doc.layers.is_empty() {
            self.doc.add_layer("Animación");
        }
        if let Some(layer) = self.doc.active_layer_mut() {
            layer.cells = cells;
        }
        self.anim_frame = index;
    }

    pub fn pause_anim(&mut self) {
        self.anim_playing = false;
        self.anim_play_token = self.anim_play_token.wrapping_add(1);
    }

    pub fn anim_object(&self, index: usize) -> Option<&AnimObject> {
        self.anim.as_ref().and_then(|a| a.objects.get(index))
    }

    pub fn anim_hit_test(&self, x: i32, y: i32) -> Option<usize> {
        self.anim
            .as_ref()
            .and_then(|a| a.hit_test(x, y, self.anim_frame))
    }

    /// Añade un asset integrado centrado en el lienzo.
    pub fn anim_add_asset(&mut self, index: usize) -> Result<(), String> {
        let asset = self
            .anim_assets
            .get(index)
            .cloned()
            .ok_or("Asset desconocido")?;
        if self.anim.is_none() {
            self.anim_start();
        }
        self.ensure_anim();
        self.sync_anim_doc();
        self.anim_record("Añadir asset");
        let mut object = AnimObject::new(0, asset.name.clone(), asset.art.clone());
        object.glyph = asset.glyph.clone();
        object.drift = asset.drift;
        let (w, h) = object.art_size();
        let frame = self.anim_frame;
        let (cols, rows) = self
            .anim
            .as_ref()
            .map(|a| (a.cols, a.rows))
            .unwrap_or((self.doc.width, self.doc.height));
        object.set_key(Key::new(
            frame,
            ((cols as i32 - w as i32) / 2).max(0),
            ((rows as i32 - h as i32) / 2).max(0),
        ));
        let index = self.anim.as_mut().ok_or("Sin proyecto")?.add_object(object);
        self.anim_sel_obj = Some(index);
        self.apply_anim_frame(frame);
        self.status = format!("Asset añadido: {}", asset.name);
        Ok(())
    }

    /// Glifos más frecuentes dentro de la selección (para autogenerar el efecto).
    pub fn anim_selection_glyphs(&self) -> Vec<char> {
        let w = self.doc.width;
        let h = self.doc.height;
        let mut counts: Vec<(char, usize)> = Vec::new();
        if let Some(layer) = self.doc.active_layer() {
            for y in 0..h {
                for x in 0..w {
                    if !self.selection.contains(x, y, w) {
                        continue;
                    }
                    let c = layer.at(x, y, w);
                    if c.a == 0 || c.ch == ' ' {
                        continue;
                    }
                    if let Some(entry) = counts.iter_mut().find(|(ch, _)| *ch == c.ch) {
                        entry.1 += 1;
                    } else {
                        counts.push((c.ch, 1));
                    }
                }
            }
        }
        counts.sort_by_key(|a| std::cmp::Reverse(a.1));
        counts.into_iter().take(8).map(|(ch, _)| ch).collect()
    }

    /// Convierte la selección (o el contenido visible) en un objeto animable.
    pub fn anim_object_from_selection(&mut self) -> Result<(), String> {
        let w = self.doc.width;
        let h = self.doc.height;
        let bounds = if self.selection.active {
            self.selection.bounds(w, h)
        } else {
            None
        };
        let (x0, y0, x1, y1) = match bounds {
            Some(b) => b,
            None => {
                let layer = self.doc.active_layer().ok_or("Sin capa activa")?;
                let mut min = (usize::MAX, usize::MAX);
                let mut max = (0usize, 0usize);
                let mut any = false;
                for y in 0..h {
                    for x in 0..w {
                        let c = layer.at(x, y, w);
                        if c.a > 0 && c.ch != ' ' {
                            any = true;
                            min = (min.0.min(x), min.1.min(y));
                            max = (max.0.max(x), max.1.max(y));
                        }
                    }
                }
                if !any {
                    return Err("No hay celdas que animar".into());
                }
                (min.0, min.1, max.0, max.1)
            }
        };
        let cw = x1 - x0 + 1;
        let ch = y1 - y0 + 1;
        let variants = self.anim_selection_glyphs();
        let layer = self.doc.active_layer().ok_or("Sin capa activa")?;
        let mut art = vec![vec![Cell::default(); cw]; ch];
        for (ly, row) in art.iter_mut().enumerate() {
            for (lx, slot) in row.iter_mut().enumerate() {
                let (x, y) = (x0 + lx, y0 + ly);
                if x < w && y < h && self.selection.contains(x, y, w) {
                    *slot = layer.at(x, y, w);
                }
            }
        }

        self.ensure_anim();
        self.anim_record("Objeto desde selección");
        let frame = self.anim_frame;
        let name = format!(
            "Objeto {}",
            self.anim.as_ref().map_or(1, |a| a.objects.len() + 1)
        );
        let mut object = AnimObject::new(0, name, art);
        object.glyph.variants = if variants.is_empty() {
            vec!['/', '\\', '|', '-']
        } else {
            variants
        };
        object.glyph.mode = crate::anim::GlyphMode::Shuffle;
        object.set_key(Key::new(frame, x0 as i32, y0 as i32));
        let index = self.anim.as_mut().ok_or("Sin proyecto")?.add_object(object);
        self.anim_sel_obj = Some(index);
        self.apply_anim_frame(frame);
        self.status = "Objeto creado desde la selección".into();
        Ok(())
    }

    /// Convierte todo el documento actual (composición de capas) en un objeto.
    pub fn anim_object_from_document(&mut self) -> Result<(), String> {
        let w = self.doc.width;
        let h = self.doc.height;
        let mut art = vec![vec![Cell::default(); w]; h];
        let mut any = false;
        for (y, row) in art.iter_mut().enumerate() {
            for (x, slot) in row.iter_mut().enumerate() {
                if let Some(c) = self.doc.composite(x, y) {
                    if c.a > 0 && c.ch != ' ' {
                        *slot = c;
                        any = true;
                    }
                }
            }
        }
        if !any {
            return Err("La imagen está vacía".into());
        }
        let variants = self.anim_selection_glyphs();
        self.ensure_anim();
        self.anim_record("Imagen como objeto");
        let frame = self.anim_frame;
        let mut object = AnimObject::new(0, "Imagen base", art);
        object.glyph.variants = if variants.is_empty() {
            vec!['/', '\\', '|', '-']
        } else {
            variants
        };
        object.set_key(Key::new(frame, 0, 0));
        let index = self.anim.as_mut().ok_or("Sin proyecto")?.add_object(object);
        self.anim_sel_obj = Some(index);
        self.apply_anim_frame(frame);
        self.status = "Imagen actual convertida en objeto".into();
        Ok(())
    }

    pub fn anim_modify_key(&mut self, index: usize, f: impl FnOnce(&mut Key)) {
        self.anim_record("Editar objeto");
        self.anim_modify_key_live(index, f);
    }

    /// Igual que `anim_modify_key` pero sin crear un paso de historial (drag).
    pub fn anim_modify_key_live(&mut self, index: usize, f: impl FnOnce(&mut Key)) {
        let frame = self.anim_frame;
        let Some(anim) = self.anim.as_mut() else {
            return;
        };
        let Some(object) = anim.objects.get_mut(index) else {
            return;
        };
        let mut key = object.sample(frame);
        key.frame = frame;
        f(&mut key);
        object.set_key(key);
        self.apply_anim_frame(frame);
    }

    pub fn anim_set_object_pos(&mut self, index: usize, x: i32, y: i32) {
        self.anim_modify_key(index, |key| {
            key.x = x;
            key.y = y;
        });
    }

    pub fn anim_remove_key(&mut self, index: usize) -> bool {
        self.anim_record("Quitar keyframe");
        let frame = self.anim_frame;
        let removed = self
            .anim
            .as_mut()
            .and_then(|a| a.objects.get_mut(index))
            .map(|o| o.remove_key(frame))
            .unwrap_or(false);
        if removed {
            self.apply_anim_frame(frame);
        }
        removed
    }

    pub fn anim_delete_object(&mut self, index: usize) {
        if self.anim.as_ref().is_none_or(|a| index >= a.objects.len()) {
            return;
        }
        self.anim_record("Eliminar objeto");
        let Some(anim) = self.anim.as_mut() else {
            return;
        };
        anim.objects.remove(index);
        if self.anim_sel_obj == Some(index) {
            self.anim_sel_obj = None;
        } else if let Some(sel) = self.anim_sel_obj {
            if sel > index {
                self.anim_sel_obj = Some(sel - 1);
            }
        }
        let frame = self.anim_frame;
        self.apply_anim_frame(frame);
        self.status = "Objeto eliminado".into();
    }

    pub fn anim_duplicate_object(&mut self, index: usize) {
        if self
            .anim
            .as_ref()
            .and_then(|a| a.objects.get(index))
            .is_none()
        {
            return;
        }
        self.anim_record("Duplicar objeto");
        let Some(anim) = self.anim.as_mut() else {
            return;
        };
        let Some(src) = anim.objects.get(index).cloned() else {
            return;
        };
        let mut copy = src;
        copy.name = format!("{} copia", copy.name);
        copy.keys = copy
            .keys
            .iter()
            .map(|key| Key {
                x: key.x + 2,
                y: key.y + 2,
                ..*key
            })
            .collect();
        if copy.keys.is_empty() {
            copy.drift = (copy.drift.0, copy.drift.1);
        }
        let at = anim.add_object(copy);
        self.anim_sel_obj = Some(at);
        let frame = self.anim_frame;
        self.apply_anim_frame(frame);
        self.status = "Objeto duplicado".into();
    }

    /// Mueve el objeto en la pila (positivo = más arriba).
    pub fn anim_reorder_object(&mut self, index: usize, delta: i32) {
        let Some(anim) = self.anim.as_mut() else {
            return;
        };
        let target = index as i32 + delta;
        if target < 0 || target as usize >= anim.objects.len() {
            return;
        }
        self.anim_record("Reordenar objeto");
        let Some(anim) = self.anim.as_mut() else {
            return;
        };
        anim.objects.swap(index, target as usize);
        self.anim_sel_obj = Some(target as usize);
        let frame = self.anim_frame;
        self.apply_anim_frame(frame);
    }

    /// Empieza a arrastrar un keyframe en la línea de tiempo.
    pub fn start_timeline_drag(&mut self, object: usize, key: usize, left: f32, width: f32) {
        self.timeline_drag = Some(TimelineDrag {
            object,
            key,
            left,
            width,
            frame: self.anim_frame,
        });
        self.anim_record("Mover keyframe");
        self.status = "Arrastrando keyframe".into();
    }

    pub fn drag_timeline_to(&mut self, pointer_x: f32) {
        let Some((object, key, left, width)) = self
            .timeline_drag
            .as_ref()
            .map(|drag| (drag.object, drag.key, drag.left, drag.width))
        else {
            return;
        };
        let len = self.anim_len();
        if len <= 1 {
            return;
        }
        let ratio = ((pointer_x - left) / width.max(1.0)).clamp(0.0, 1.0);
        let frame = (ratio * (len - 1) as f32).round() as usize;
        if let Some(drag) = self.timeline_drag.as_mut() {
            drag.frame = frame;
        }
        if let Some(target) = self.anim.as_mut().and_then(|a| a.objects.get_mut(object)) {
            if let Some(slot) = target.keys.get_mut(key) {
                slot.frame = frame;
            }
        }
        let current = self.anim_frame;
        self.apply_anim_frame(current);
    }

    pub fn end_timeline_drag(&mut self) {
        let Some(drag) = self.timeline_drag.take() else {
            return;
        };
        if let Some(object) = self
            .anim
            .as_mut()
            .and_then(|a| a.objects.get_mut(drag.object))
        {
            object.keys.sort_by_key(|key| key.frame);
        }
        let current = self.anim_frame;
        self.apply_anim_frame(current);
        self.status = format!("Keyframe en el fotograma {}", drag.frame);
        self.anim_future.clear();
    }

    /// Clic en la pista: salta al fotograma indicado.
    pub fn seek_timeline(&mut self, pointer_x: f32, left: f32, width: f32) {
        let len = self.anim_len();
        if len == 0 {
            return;
        }
        let ratio = ((pointer_x - left) / width.max(1.0)).clamp(0.0, 1.0);
        let frame = (ratio * (len.saturating_sub(1)) as f32).round() as usize;
        self.pause_anim();
        self.apply_anim_frame(frame);
    }

    // ---- Selector de color propio ------------------------------------

    pub fn open_picker(&mut self, label: &str, rgb: Rgb, set: fn(&mut Editor, Rgb)) {
        let (h, s, v) = engine::rgb_to_hsv(rgb);
        self.picker = Some(ColorPicker {
            label: label.to_string(),
            set,
            rgb,
            h,
            s,
            v,
            drag: None,
        });
    }

    pub fn close_picker(&mut self) {
        self.picker = None;
    }

    fn picker_apply(&mut self) {
        let Some((h, s, v, set)) = self
            .picker
            .as_ref()
            .map(|picker| (picker.h, picker.s, picker.v, picker.set))
        else {
            return;
        };
        let rgb = engine::hsv_to_rgb(h, s, v);
        if let Some(picker) = self.picker.as_mut() {
            picker.rgb = rgb;
        }
        set(self, rgb);
    }

    pub fn picker_set_sv(&mut self, s: f32, v: f32) {
        if let Some(picker) = self.picker.as_mut() {
            picker.s = s.clamp(0.0, 1.0);
            picker.v = v.clamp(0.0, 1.0);
        }
        self.picker_apply();
    }

    pub fn picker_set_hue(&mut self, h: f32) {
        if let Some(picker) = self.picker.as_mut() {
            picker.h = h.rem_euclid(360.0);
        }
        self.picker_apply();
    }

    pub fn picker_set_rgb(&mut self, rgb: Rgb) {
        let (h, s, v) = engine::rgb_to_hsv(rgb);
        if let Some(picker) = self.picker.as_mut() {
            picker.rgb = rgb;
            picker.h = h;
            picker.s = s;
            picker.v = v;
        }
        self.picker_apply();
    }

    pub fn picker_drag_sv(&mut self, x: f32, y: f32, left: f32, top: f32, width: f32, height: f32) {
        let s = ((x - left) / width.max(1.0)).clamp(0.0, 1.0);
        let v = 1.0 - ((y - top) / height.max(1.0)).clamp(0.0, 1.0);
        self.picker_set_sv(s, v);
    }

    pub fn picker_drag_hue(&mut self, x: f32, left: f32, width: f32) {
        let h = ((x - left) / width.max(1.0)).clamp(0.0, 1.0) * 360.0;
        self.picker_set_hue(h);
    }

    ///
    /// `snapshot` es siempre el estado previo al arrastre, así que la operación
    /// es idempotente: repetirla en cada evento de puntero no acumula copias.
    pub fn shift_cells(
        &mut self,
        dx: i32,
        dy: i32,
        snapshot: &[Cell],
        mask: Option<&[u8]>,
        duplicate: bool,
    ) {
        let w = self.doc.width;
        let h = self.doc.height;
        if snapshot.len() != w * h {
            return;
        }
        let Some(layer) = self.doc.active_layer_mut() else {
            return;
        };
        if layer.locked {
            return;
        }
        let mut next = vec![Cell::default(); w * h];
        if duplicate {
            next.copy_from_slice(snapshot);
        } else if let Some(mask) = mask {
            for (i, slot) in next.iter_mut().enumerate() {
                if mask[i] == 0 {
                    *slot = snapshot[i];
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                if let Some(mask) = mask {
                    if mask[y * w + x] == 0 {
                        continue;
                    }
                }
                let tx = x as i32 + dx;
                let ty = y as i32 + dy;
                if tx >= 0 && ty >= 0 && (tx as usize) < w && (ty as usize) < h {
                    next[ty as usize * w + tx as usize] = snapshot[y * w + x];
                }
            }
        }
        layer.cells = next;
    }

    /// Desplaza con flechas la selección activa, la capa o el objeto animado.
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        if self.anim.is_some() {
            if let Some(index) = self.anim_sel_obj {
                let frame = self.anim_frame;
                let mut moved = false;
                if let Some(object) = self.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                    let mut key = object.sample(frame);
                    key.frame = frame;
                    key.x += dx;
                    key.y += dy;
                    object.set_key(key);
                    moved = true;
                }
                if moved {
                    self.apply_anim_frame(frame);
                    self.status = format!("Objeto movido {dx},{dy}");
                    return;
                }
            }
            self.status = "Selecciona un objeto para moverlo con las flechas".into();
            return;
        }
        let snapshot = self
            .doc
            .active_layer()
            .map(|l| l.cells.clone())
            .unwrap_or_default();
        let mask = if self.selection.active {
            Some(self.selection.mask.clone())
        } else {
            None
        };
        self.record("Mover");
        self.shift_cells(dx, dy, &snapshot, mask.as_deref(), false);
        self.status = format!("Movido {dx},{dy}");
    }

    pub fn delete_selection(&mut self) {
        if !self.selection.active {
            self.status = "No hay selección".into();
            return;
        }
        self.record("Borrar selección");
        let w = self.doc.width;
        let h = self.doc.height;
        let mask = self.selection.mask.clone();
        if let Some(layer) = self.doc.active_layer_mut() {
            if layer.locked {
                self.status = "La capa está bloqueada".into();
                return;
            }
            for y in 0..h {
                for x in 0..w {
                    if mask[y * w + x] > 0 {
                        layer.cells[y * w + x].clear();
                    }
                }
            }
        }
        self.status = "Selección borrada".into();
    }

    pub fn copy_selection(&mut self, cut: bool) {
        if !self.selection.active {
            self.status = "No hay selección".into();
            return;
        }
        let w = self.doc.width;
        let h = self.doc.height;
        let mask = self.selection.mask.clone();
        let (x0, y0, x1, y1) = match self.selection.bounds(w, h) {
            Some(b) => b,
            None => return,
        };
        let layer = match self.doc.active_layer() {
            Some(l) => l,
            None => return,
        };
        let cw = x1 - x0 + 1;
        let ch = y1 - y0 + 1;
        let mut cells = vec![Cell::default(); cw * ch];
        for y in 0..ch {
            for x in 0..cw {
                if mask[(y0 + y) * w + (x0 + x)] > 0 {
                    cells[y * cw + x] = layer.at(x0 + x, y0 + y, w);
                }
            }
        }
        self.clipboard = Some(Clipboard {
            cells,
            width: cw,
            height: ch,
            x: x0,
            y: y0,
        });
        if cut {
            self.record("Cortar");
            let mask2 = mask.clone();
            if let Some(layer) = self.doc.active_layer_mut() {
                for y in 0..h {
                    for x in 0..w {
                        if mask2[y * w + x] > 0 {
                            layer.cells[y * w + x].clear();
                        }
                    }
                }
            }
        }
        self.status = if cut {
            "Cortado".into()
        } else {
            "Copiado".into()
        };
    }

    pub fn paste(&mut self) {
        let (cx, cy, cw, ch) = match &self.clipboard {
            Some(c) => (c.x, c.y, c.width, c.height),
            None => {
                self.status = "El portapapeles está vacío".into();
                return;
            }
        };
        let cells = match &self.clipboard {
            Some(c) => c.cells.clone(),
            None => Vec::new(),
        };
        self.record("Pegar");
        let index = self.doc.add_layer("Pegado");
        let w = self.doc.width;
        let h = self.doc.height;
        if let Some(layer) = self.doc.layers.get_mut(index) {
            for y in 0..ch {
                for x in 0..cw {
                    let dx = cx + x;
                    let dy = cy + y;
                    if dx < w && dy < h {
                        layer.set(dx, dy, w, cells[y * cw + x]);
                    }
                }
            }
        }
        self.status = "Pegado como capa nueva".into();
    }

    pub fn remove_background(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let tolerance = self.opts.tolerance;
        self.record("Quitar fondo");
        let removed = if let Some(layer) = self.doc.active_layer_mut() {
            engine::clear_background_layer(layer, w, h, tolerance)
        } else {
            0
        };
        self.status = format!("Fondo eliminado: {removed} celdas");
    }

    pub fn select_background(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let tolerance = self.opts.tolerance;
        let layer = match self.doc.active_layer() {
            Some(l) => l,
            None => return,
        };
        let mut mask = vec![0u8; w * h];
        // Semilla desde la esquina superior izquierda y crecimiento por color.
        let key = layer.at(0, 0, w).fg;
        let tol = (tolerance.clamp(0, 100) as f32 / 100.0 * 255.0).powi(2) as u32;
        let mut visited = vec![false; w * h];
        let mut stack = vec![(0usize, 0usize)];
        while let Some((x, y)) = stack.pop() {
            let idx = y * w + x;
            if visited[idx] {
                continue;
            }
            visited[idx] = true;
            let c = layer.at(x, y, w);
            if c.a == 0 || engine::color_distance(c.fg, key) <= tol {
                mask[idx] = 255;
            } else {
                continue;
            }
            for (nx, ny) in engine::neighbors(x, y, w, h) {
                stack.push((nx, ny));
            }
        }
        self.commit_mask(mask, SelectMode::Replace);
    }

    pub fn auto_levels(&mut self) {
        self.record("Auto niveles");
        if let Some(layer) = self.doc.active_layer_mut() {
            engine::level_cells(&mut layer.cells);
        }
        self.status = "Niveles ajustados".into();
    }

    pub fn grayscale(&mut self) {
        self.record("Escala de grises");
        if let Some(layer) = self.doc.active_layer_mut() {
            engine::grayscale_cells(&mut layer.cells);
        }
        self.status = "Escala de grises aplicada".into();
    }

    pub fn invert_colors(&mut self) {
        self.record("Invertir colores");
        if let Some(layer) = self.doc.active_layer_mut() {
            engine::invert_cells(&mut layer.cells);
        }
        self.status = "Colores invertidos".into();
    }

    pub fn new_document(&mut self, width: usize, height: usize, name: String) {
        self.record("Nuevo documento");
        let mut doc = Doc::new(width, height);
        doc.name = if name.trim().is_empty() {
            "Sin título".into()
        } else {
            name
        };
        doc.bg = self.import.bg;
        self.doc = doc;
        self.anim = None;
        self.anim_playing = false;
        self.anim_sel_obj = None;
        self.selection.reset(self.doc.width, self.doc.height);
        self.show_welcome = false;
        self.status = "Documento nuevo".into();
    }

    pub fn resize_canvas(&mut self, width: usize, height: usize) {
        self.record("Tamaño del lienzo");
        let width = width.max(4);
        let height = height.max(4);
        self.doc.resize(width, height);
        if let Some(anim) = self.anim.as_mut() {
            anim.cols = width;
            anim.rows = height;
        }
        self.selection.reset(self.doc.width, self.doc.height);
        if self.anim.is_some() {
            let frame = self.anim_frame.min(self.anim_len().saturating_sub(1));
            self.apply_anim_frame(frame);
            self.status = format!("Animación: {width}x{height} celdas");
        } else {
            self.status = format!("Lienzo: {}x{} celdas", self.doc.width, self.doc.height);
        }
    }

    pub fn selection_summary(&self) -> String {
        if !self.selection.active {
            return "Sin selección".into();
        }
        let n = self.selection.mask.iter().filter(|v| **v > 0).count();
        format!("{n} celdas")
    }

    pub fn active_cell(&self) -> Cell {
        self.hover
            .and_then(|(x, y)| self.doc.active_layer().map(|l| l.at(x, y, self.doc.width)))
            .unwrap_or_default()
    }

    pub fn set_fg(&mut self, rgb: Rgb) {
        self.opts.fg = rgb;
    }

    pub fn shift_layer(&mut self, dx: i32, dy: i32, snapshot: &[Cell]) {
        self.shift_cells(dx, dy, snapshot, None, false);
    }
}

pub struct Ctx {
    pub ed: Rc<RefCell<Editor>>,
    pub ver: leptos::RwSignal<u32>,
    pub canvas: leptos::NodeRef<leptos::html::Canvas>,
    pub redraw_pending: Rc<std::cell::Cell<bool>>,
    pub preview_canvas: Rc<RefCell<Option<web_sys::HtmlCanvasElement>>>,
    pub preview_ver: Rc<std::cell::Cell<u32>>,
    /// Señal para refrescar los controles del inspector del timeline tras
    /// restablecer, fijar/quitar keyframes o cambiar de fotograma con claves.
    pub inspector_ver: leptos::RwSignal<u32>,
}

impl Clone for Ctx {
    fn clone(&self) -> Self {
        Self {
            ed: self.ed.clone(),
            ver: self.ver,
            canvas: self.canvas,
            redraw_pending: self.redraw_pending.clone(),
            preview_canvas: self.preview_canvas.clone(),
            preview_ver: self.preview_ver.clone(),
            inspector_ver: self.inspector_ver,
        }
    }
}

impl Ctx {
    pub fn new(ed: Rc<RefCell<Editor>>) -> Self {
        Self {
            ed,
            ver: leptos::create_rw_signal(0),
            canvas: leptos::create_node_ref(),
            redraw_pending: Rc::new(std::cell::Cell::new(false)),
            preview_canvas: Rc::new(RefCell::new(None)),
            preview_ver: Rc::new(std::cell::Cell::new(u32::MAX)),
            inspector_ver: leptos::create_rw_signal(0),
        }
    }

    /// Fuerza a reconstruir el contenido del inspector con los valores actuales.
    pub fn refresh_inspector(&self) {
        let next = self.inspector_ver.get_untracked().wrapping_add(1);
        self.inspector_ver.set(next);
    }

    pub fn bump(&self) {
        let next = self.ver.get().wrapping_add(1);
        self.ver.set(next);
        self.schedule_redraw();
    }

    pub fn schedule_redraw(&self) {
        if self.redraw_pending.get() {
            return;
        }
        self.redraw_pending.set(true);
        let ctx = self.clone();
        let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
            ctx.redraw_pending.set(false);
            crate::render::paint(&ctx);
        });
        if let Some(win) = web_sys::window() {
            let _ = win.request_animation_frame(cb.unchecked_ref());
        }
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Editor) -> R) -> R {
        let out = {
            let mut ed = self.ed.borrow_mut();
            f(&mut ed)
        };
        self.bump();
        out
    }

    /// Actualiza el editor sin re-renderizar la UI. Se usa durante el arrastre de
    /// sliders para no destruir el propio input; el repintado del lienzo sí se
    /// programa aparte.
    pub fn with_silent<R>(&self, f: impl FnOnce(&mut Editor) -> R) -> R {
        let out = {
            let mut ed = self.ed.borrow_mut();
            f(&mut ed)
        };
        self.schedule_redraw();
        out
    }

    pub fn read<R>(&self, f: impl FnOnce(&Editor) -> R) -> R {
        let ed = self.ed.borrow();
        f(&ed)
    }

    pub fn fit(&self) {
        let (w, h) = self.canvas_size();
        self.with(|ed| ed.fit_view(w, h));
    }

    pub fn canvas_size(&self) -> (f32, f32) {
        self.canvas
            .get()
            .map(|c| (c.client_width() as f32, c.client_height() as f32))
            .unwrap_or((1200.0, 800.0))
    }
}

pub fn starter_glyphs() -> GlyphSet {
    GlyphSet::build(&CHARSETS[0].chars())
}

pub fn white() -> Rgb {
    WHITE
}

pub fn _unused(_: Dither, _: Blend) {}
