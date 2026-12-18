//! Herramientas de edición e interacción con el lienzo.

use crate::editor::{Ctx, Drag, DragKind, SelectMode};
use crate::engine::{self, color_distance};
use crate::model::{Cell, Rgb, BLACK, WHITE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Move,
    Pencil,
    Eraser,
    Fill,
    Gradient,
    Text,
    Shape,
    RectSelect,
    Lasso,
    Wand,
    Object,
    Eyedropper,
    Hand,
    Zoom,
}

impl Tool {
    pub const ALL: [Tool; 14] = [
        Tool::Move,
        Tool::Pencil,
        Tool::Eraser,
        Tool::Fill,
        Tool::Gradient,
        Tool::Text,
        Tool::Shape,
        Tool::RectSelect,
        Tool::Lasso,
        Tool::Wand,
        Tool::Object,
        Tool::Eyedropper,
        Tool::Hand,
        Tool::Zoom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Move => "Mover",
            Tool::Pencil => "Lápiz de caracteres",
            Tool::Eraser => "Borrador",
            Tool::Fill => "Relleno",
            Tool::Gradient => "Degradado",
            Tool::Text => "Texto",
            Tool::Shape => "Formas",
            Tool::RectSelect => "Selección rectangular",
            Tool::Lasso => "Lazo",
            Tool::Wand => "Varita mágica",
            Tool::Object => "Selección de objeto",
            Tool::Eyedropper => "Cuentagotas",
            Tool::Hand => "Mano",
            Tool::Zoom => "Zoom",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Tool::Move => "V",
            Tool::Pencil => "B",
            Tool::Eraser => "E",
            Tool::Fill => "G",
            Tool::Gradient => "R",
            Tool::Text => "T",
            Tool::Shape => "U",
            Tool::RectSelect => "M",
            Tool::Lasso => "L",
            Tool::Wand => "W",
            Tool::Object => "O",
            Tool::Eyedropper => "I",
            Tool::Hand => "H",
            Tool::Zoom => "Z",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Tool::Move => "move",
            Tool::Pencil => "pencil",
            Tool::Eraser => "eraser",
            Tool::Fill => "fill",
            Tool::Gradient => "gradient",
            Tool::Text => "text",
            Tool::Shape => "shape",
            Tool::RectSelect => "marquee",
            Tool::Lasso => "lasso",
            Tool::Wand => "wand",
            Tool::Object => "object",
            Tool::Eyedropper => "eyedropper",
            Tool::Hand => "hand",
            Tool::Zoom => "zoom",
        }
    }

    pub fn is_selection(self) -> bool {
        matches!(
            self,
            Tool::RectSelect | Tool::Lasso | Tool::Wand | Tool::Object
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Rect,
    Ellipse,
    Triangle,
    Diamond,
    Star,
    Arrow,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 7] = [
        ShapeKind::Line,
        ShapeKind::Rect,
        ShapeKind::Ellipse,
        ShapeKind::Triangle,
        ShapeKind::Diamond,
        ShapeKind::Star,
        ShapeKind::Arrow,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Line => "Línea",
            ShapeKind::Rect => "Rectángulo",
            ShapeKind::Ellipse => "Elipse",
            ShapeKind::Triangle => "Triángulo",
            ShapeKind::Diamond => "Rombo",
            ShapeKind::Star => "Estrella",
            ShapeKind::Arrow => "Flecha",
        }
    }
    pub fn from_index(index: i32) -> Self {
        Self::ALL
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(ShapeKind::Line)
    }
    pub fn index(self) -> i32 {
        Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0) as i32
    }
}

#[derive(Clone, Debug)]
pub struct ToolOptions {
    pub fg: Rgb,
    pub bg: Rgb,
    pub ch: char,
    pub brush: u32,
    pub tolerance: u32,
    pub contiguous: bool,
    pub feather: u32,
    pub shape: ShapeKind,
    pub text: String,
    pub select_mode: SelectMode,
    pub fill_bg: bool,
    pub mono: bool,
}

impl Default for ToolOptions {
    fn default() -> Self {
        Self {
            fg: WHITE,
            bg: BLACK,
            ch: '#',
            brush: 1,
            tolerance: 24,
            contiguous: true,
            feather: 0,
            shape: ShapeKind::Line,
            text: "ASCII".into(),
            select_mode: SelectMode::Replace,
            fill_bg: false,
            mono: false,
        }
    }
}

fn layer_cell(ed: &crate::editor::Editor, x: usize, y: usize) -> Cell {
    ed.doc
        .active_layer()
        .map(|l| l.at(x, y, ed.doc.width))
        .unwrap_or_default()
}

fn set_cell(ed: &mut crate::editor::Editor, x: usize, y: usize, cell: Cell) {
    let w = ed.doc.width;
    if let Some(layer) = ed.doc.active_layer_mut() {
        if layer.locked {
            return;
        }
        layer.set(x, y, w, cell);
    }
}

fn current_cell(ed: &crate::editor::Editor) -> Cell {
    Cell {
        ch: if ed.opts.ch == '\0' { ' ' } else { ed.opts.ch },
        fg: ed.opts.fg,
        bg: ed.opts.bg,
        a: if ed.opts.ch == ' ' { 0 } else { 255 },
        ba: if ed.opts.fill_bg { 255 } else { 0 },
    }
}

pub fn paint_cell(ed: &mut crate::editor::Editor, x: usize, y: usize, erase: bool) {
    if !ed.selection.contains(x, y, ed.doc.width) {
        return;
    }
    let cell = if erase {
        Cell::default()
    } else {
        let cell = current_cell(ed);
        if cell.ch == ' ' {
            Cell::default()
        } else {
            cell
        }
    };
    set_cell(ed, x, y, cell);
}

pub fn paint_brush(ed: &mut crate::editor::Editor, cx: i32, cy: i32, erase: bool) {
    let size = ed.opts.brush.max(1) as i32;
    let start = -(size - 1) / 2;
    for dy in 0..size {
        for dx in 0..size {
            let x = cx + start + dx;
            let y = cy + start + dy;
            if ed.in_bounds(x, y) {
                paint_cell(ed, x as usize, y as usize, erase);
            }
        }
    }
}

pub fn paint_line(ed: &mut crate::editor::Editor, x0: i32, y0: i32, x1: i32, y1: i32, erase: bool) {
    let (mut x0, mut y0) = (x0, y0);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        paint_brush(ed, x0, y0, erase);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn flood_fill(ed: &mut crate::editor::Editor, x: usize, y: usize) {
    let target = layer_cell(ed, x, y);
    let replacement = current_cell(ed);
    if target.ch == replacement.ch && target.fg == replacement.fg && target.a == replacement.a {
        return;
    }
    let tolerance = (ed.opts.tolerance as f32 / 100.0 * 255.0).powi(2) as u32;
    let w = ed.doc.width;
    let h = ed.doc.height;
    let mut count = 0;
    if ed.opts.contiguous {
        let mut visited = vec![false; w * h];
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            let idx = cy * w + cx;
            if visited[idx] {
                continue;
            }
            visited[idx] = true;
            let c = layer_cell(ed, cx, cy);
            if c.ch != target.ch || color_distance(c.fg, target.fg) > tolerance {
                continue;
            }
            if !ed.selection.contains(cx, cy, w) {
                continue;
            }
            set_cell(ed, cx, cy, replacement);
            count += 1;
            for (nx, ny) in engine::neighbors(cx, cy, w, h) {
                stack.push((nx, ny));
            }
        }
    } else {
        for cy in 0..h {
            for cx in 0..w {
                if !ed.selection.contains(cx, cy, w) {
                    continue;
                }
                let c = layer_cell(ed, cx, cy);
                if c.ch == target.ch && color_distance(c.fg, target.fg) <= tolerance {
                    set_cell(ed, cx, cy, replacement);
                    count += 1;
                }
            }
        }
    }
    ed.status = format!("Relleno: {count} celdas");
}

fn shape_stroke(mut put: impl FnMut(i32, i32), x0: i32, y0: i32, x1: i32, y1: i32) {
    let (mut cx, mut cy) = (x0, y0);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put(cx, cy);
        if cx == x1 && cy == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            cx += sx;
        }
        if e2 <= dx {
            err += dx;
            cy += sy;
        }
    }
}

pub fn apply_shape(ed: &mut crate::editor::Editor, x0: i32, y0: i32, x1: i32, y1: i32) {
    let cell = current_cell(ed);
    let kind = ed.opts.shape;
    let w = ed.doc.width as i32;
    let h = ed.doc.height as i32;
    let mut put = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let (x, y) = (x as usize, y as usize);
            if ed.selection.contains(x, y, ed.doc.width) {
                set_cell(ed, x, y, cell);
            }
        }
    };
    match kind {
        ShapeKind::Line => shape_stroke(&mut put, x0, y0, x1, y1),
        ShapeKind::Arrow => {
            shape_stroke(&mut put, x0, y0, x1, y1);
            let angle = ((y1 - y0) as f32).atan2((x1 - x0) as f32);
            let span = ((x1 - x0).abs().max((y1 - y0).abs()) as f32 * 0.35).clamp(2.0, 9.0);
            for side in [-0.55f32, 0.55] {
                let hx = x1 as f32 - span * (angle + side).cos();
                let hy = y1 as f32 - span * (angle + side).sin();
                shape_stroke(&mut put, x1, y1, hx.round() as i32, hy.round() as i32);
            }
        }
        ShapeKind::Rect => {
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            let (ya, yb) = (y0.min(y1), y0.max(y1));
            for x in xa..=xb {
                put(x, ya);
                put(x, yb);
            }
            for y in ya..=yb {
                put(xa, y);
                put(xb, y);
            }
        }
        ShapeKind::Ellipse => {
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            let (ya, yb) = (y0.min(y1), y0.max(y1));
            let cx = (xa + xb) as f32 / 2.0;
            let cy = (ya + yb) as f32 / 2.0;
            let rx = ((xb - xa) as f32 / 2.0).max(0.5);
            let ry = ((yb - ya) as f32 / 2.0).max(0.5);
            let steps = (((rx + ry) * 4.0) as usize).max(24);
            for i in 0..steps {
                let t = i as f32 / steps as f32 * std::f32::consts::TAU;
                let x = cx + rx * t.cos();
                let y = cy + ry * t.sin();
                put(x.round() as i32, y.round() as i32);
            }
        }
        ShapeKind::Triangle => {
            let cx = (x0 + x1) / 2;
            let (ya, yb) = (y0.min(y1), y0.max(y1));
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            shape_stroke(&mut put, cx, ya, xa, yb);
            shape_stroke(&mut put, cx, ya, xb, yb);
            shape_stroke(&mut put, xa, yb, xb, yb);
        }
        ShapeKind::Diamond => {
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            let (ya, yb) = (y0.min(y1), y0.max(y1));
            let cx = (xa + xb) / 2;
            let cy = (ya + yb) / 2;
            shape_stroke(&mut put, cx, ya, xb, cy);
            shape_stroke(&mut put, xb, cy, cx, yb);
            shape_stroke(&mut put, cx, yb, xa, cy);
            shape_stroke(&mut put, xa, cy, cx, ya);
        }
        ShapeKind::Star => {
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            let (ya, yb) = (y0.min(y1), y0.max(y1));
            let cx = (xa + xb) as f32 / 2.0;
            let cy = (ya + yb) as f32 / 2.0;
            let rx = ((xb - xa) as f32 / 2.0).max(0.5);
            let ry = ((yb - ya) as f32 / 2.0).max(0.5);
            let points: Vec<(i32, i32)> = (0..10)
                .map(|i| {
                    let angle =
                        -std::f32::consts::FRAC_PI_2 + i as f32 / 10.0 * std::f32::consts::TAU;
                    let scale = if i % 2 == 0 { 1.0 } else { 0.42 };
                    (
                        (cx + rx * scale * angle.cos()).round() as i32,
                        (cy + ry * scale * angle.sin()).round() as i32,
                    )
                })
                .collect();
            for i in 0..points.len() {
                let a = points[i];
                let b = points[(i + 1) % points.len()];
                shape_stroke(&mut put, a.0, a.1, b.0, b.1);
            }
        }
    }
}

pub fn apply_gradient(ed: &mut crate::editor::Editor, x0: i32, y0: i32, x1: i32, y1: i32) {
    let w = ed.doc.width;
    let h = ed.doc.height;
    let vx = (x1 - x0) as f32;
    let vy = (y1 - y0) as f32;
    let len2 = (vx * vx + vy * vy).max(1.0);
    let chars = ed.chars.clone();
    let ramp: Vec<usize> = {
        let glyphs = &ed.glyphs;
        (0..=255)
            .map(|i| glyphs.ramp_index(i as f32 / 255.0, false))
            .collect()
    };
    let fg = ed.opts.fg;
    let bg = ed.opts.bg;
    for y in 0..h {
        for x in 0..w {
            if !ed.selection.contains(x, y, w) {
                continue;
            }
            let px = x as f32 - x0 as f32;
            let py = y as f32 - y0 as f32;
            let t = ((px * vx + py * vy) / len2).clamp(0.0, 1.0);
            let gi = ramp[(t * 255.0) as usize];
            let ch = chars[gi];
            let color = engine::lerp_color(fg, bg, t);
            set_cell(
                ed,
                x,
                y,
                Cell {
                    ch,
                    fg: color,
                    bg,
                    a: 255,
                    ba: 0,
                },
            );
        }
    }
}

pub fn stamp_text(ed: &mut crate::editor::Editor, x: i32, y: i32) {
    let text = ed.opts.text.clone();
    let cell = current_cell(ed);
    let w = ed.doc.width;
    for (row, line) in text.lines().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let px = x + col as i32;
            let py = y + row as i32;
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < ed.doc.height {
                let (px, py) = (px as usize, py as usize);
                if ed.selection.contains(px, py, w) {
                    set_cell(ed, px, py, Cell { ch, ..cell });
                }
            }
        }
    }
}

pub fn rect_mask(w: usize, h: usize, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<u8> {
    let mut mask = vec![0u8; w * h];
    let (xa, xb) = (x0.min(x1).max(0), x0.max(x1).min(w as i32 - 1));
    let (ya, yb) = (y0.min(y1).max(0), y0.max(y1).min(h as i32 - 1));
    for y in ya..=yb {
        for x in xa..=xb {
            if x >= 0 && y >= 0 {
                mask[y as usize * w + x as usize] = 255;
            }
        }
    }
    mask
}

pub fn ellipse_mask(w: usize, h: usize, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<u8> {
    let mut mask = vec![0u8; w * h];
    let (xa, xb) = (x0.min(x1), x0.max(x1));
    let (ya, yb) = (y0.min(y1), y0.max(y1));
    let cx = (xa + xb) as f32 / 2.0;
    let cy = (ya + yb) as f32 / 2.0;
    let rx = ((xb - xa) as f32 / 2.0).max(0.5);
    let ry = ((yb - ya) as f32 / 2.0).max(0.5);
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 + 0.5 - cx) / rx;
            let ny = (y as f32 + 0.5 - cy) / ry;
            if nx * nx + ny * ny <= 1.0 {
                mask[y * w + x] = 255;
            }
        }
    }
    mask
}

pub fn lasso_mask(w: usize, h: usize, points: &[(i32, i32)]) -> Vec<u8> {
    let mut mask = vec![0u8; w * h];
    if points.len() < 3 {
        return mask;
    }
    for y in 0..h {
        for x in 0..w {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (xi, yi) = (points[i].0 as f32, points[i].1 as f32);
                let (xj, yj) = (points[j].0 as f32, points[j].1 as f32);
                if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-6) + xi)
                {
                    inside = !inside;
                }
                j = i;
            }
            if inside {
                mask[y * w + x] = 255;
            }
        }
    }
    mask
}

pub fn combine_mask(base: Option<&[u8]>, incoming: &[u8], mode: SelectMode) -> Vec<u8> {
    match mode {
        SelectMode::Replace => incoming.to_vec(),
        SelectMode::Add => base
            .map(|b| b.iter().zip(incoming).map(|(a, c)| (*a).max(*c)).collect())
            .unwrap_or_else(|| incoming.to_vec()),
        SelectMode::Subtract => base
            .map(|b| {
                b.iter()
                    .zip(incoming)
                    .map(|(a, c)| if *c > 0 { 0 } else { *a })
                    .collect()
            })
            .unwrap_or_else(|| vec![0; incoming.len()]),
        SelectMode::Intersect => base
            .map(|b| b.iter().zip(incoming).map(|(a, c)| (*a).min(*c)).collect())
            .unwrap_or_else(|| vec![0; incoming.len()]),
    }
}

fn feather_mask(mask: &mut [u8], w: usize, h: usize, radius: u32) {
    if radius == 0 {
        return;
    }
    let mut current = mask.to_vec();
    for _ in 0..radius {
        let mut next = current.clone();
        for y in 0..h {
            for x in 0..w {
                let mut sum = 0u32;
                let mut n = 0u32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                            sum += current[ny as usize * w + nx as usize] as u32;
                            n += 1;
                        }
                    }
                }
                next[y * w + x] = (sum / n.max(1)) as u8;
            }
        }
        current = next;
    }
    mask.copy_from_slice(&current);
}

pub fn on_down(ctx: &Ctx, sx: f32, sy: f32, shift: bool, alt: bool, middle: bool) {
    let mut ed = ctx.ed.borrow_mut();
    let (x, y) = ed.screen_to_cell(sx, sy);
    let tool = if middle || ed.panning_space {
        Tool::Hand
    } else {
        ed.tool
    };
    let start_pan = (ed.view.pan_x, ed.view.pan_y);
    match tool {
        Tool::Hand => {
            ed.drag = Some(Drag {
                kind: DragKind::Pan,
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: Vec::new(),
                layer_snapshot: None,
                recorded: false,
                shift,
                alt,
                move_mask: None,
                object: None,
                obj_start: (0, 0),
                base_mask: None,
            });
        }
        Tool::Zoom => {
            ed.zoom_at(if alt { 0.7 } else { 1.4 }, sx, sy);
        }
        Tool::Move => {
            // En modo animación, V selecciona y arrastra objetos del proyecto.
            if ed.anim.is_some() {
                if let Some(index) = ed.anim_hit_test(x, y) {
                    ed.anim_record("Mover objeto");
                    ed.anim_sel_obj = Some(index);
                    let frame = ed.anim_frame;
                    let base = ed
                        .anim
                        .as_ref()
                        .and_then(|a| a.objects.get(index))
                        .map(|o| o.sample(frame))
                        .map(|k| (k.x, k.y))
                        .unwrap_or((0, 0));
                    ed.drag = Some(Drag {
                        kind: DragKind::AnimMove,
                        start: (x, y),
                        last: (x, y),
                        start_pan,
                        start_screen: (sx, sy),
                        lasso: Vec::new(),
                        layer_snapshot: None,
                        move_mask: None,
                        object: Some(index),
                        obj_start: base,
                        recorded: true,
                        shift,
                        alt,
                        base_mask: None,
                    });
                    drop(ed);
                    ctx.bump();
                    return;
                }
                // Clic en vacío dentro de Animación: solo deselecciona.
                ed.anim_sel_obj = None;
                ed.status = "Ningún objeto seleccionado".into();
                drop(ed);
                ctx.bump();
                return;
            }
            // Con selección activa mueve solo su contenido; sin ella, la capa.
            let mask = if ed.selection.active
                && x >= 0
                && y >= 0
                && ed.selection.contains(x as usize, y as usize, ed.doc.width)
            {
                Some(ed.selection.mask.clone())
            } else {
                None
            };
            ed.record(if mask.is_some() {
                "Mover selección"
            } else {
                "Mover capa"
            });
            let snapshot = ed.doc.active_layer().map(|l| l.cells.clone());
            ed.drag = Some(Drag {
                kind: DragKind::Move,
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: Vec::new(),
                layer_snapshot: snapshot,
                recorded: true,
                shift,
                alt,
                move_mask: mask,
                object: None,
                obj_start: (0, 0),
                base_mask: None,
            });
        }
        Tool::Pencil | Tool::Eraser => {
            let erase = tool == Tool::Eraser;
            ed.record(if erase { "Borrar" } else { "Pincel" });
            paint_brush(&mut ed, x, y, erase);
            ed.drag = Some(Drag {
                kind: if erase {
                    DragKind::Eraser
                } else {
                    DragKind::Pencil
                },
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: Vec::new(),
                layer_snapshot: None,
                recorded: true,
                shift,
                alt,
                move_mask: None,
                object: None,
                obj_start: (0, 0),
                base_mask: None,
            });
            drop(ed);
            ctx.bump();
        }
        Tool::Fill => {
            if x >= 0 && y >= 0 && ed.in_bounds(x, y) {
                ed.record("Relleno");
                flood_fill(&mut ed, x as usize, y as usize);
            }
            drop(ed);
            ctx.bump();
        }
        Tool::Gradient => {
            ed.record("Degradado");
            ed.drag = Some(Drag {
                kind: DragKind::Gradient,
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: Vec::new(),
                layer_snapshot: None,
                recorded: true,
                shift,
                alt,
                move_mask: None,
                object: None,
                obj_start: (0, 0),
                base_mask: None,
            });
        }
        Tool::Text => {
            ed.record("Texto");
            stamp_text(&mut ed, x, y);
            drop(ed);
            ctx.bump();
        }
        Tool::Shape => {
            ed.record("Forma");
            ed.drag = Some(Drag {
                kind: DragKind::Shape,
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: Vec::new(),
                layer_snapshot: None,
                recorded: true,
                shift,
                alt,
                move_mask: None,
                object: None,
                obj_start: (0, 0),
                base_mask: None,
            });
        }
        Tool::RectSelect => {
            ed.record("Selección");
            let base = if ed.opts.select_mode == SelectMode::Replace {
                None
            } else {
                Some(ed.selection.mask.clone())
            };
            ed.drag = Some(Drag {
                kind: DragKind::SelectRect,
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: Vec::new(),
                layer_snapshot: None,
                recorded: true,
                shift,
                alt,
                move_mask: None,
                object: None,
                obj_start: (0, 0),
                base_mask: base,
            });
        }
        Tool::Lasso => {
            ed.record("Lazo");
            let base = if ed.opts.select_mode == SelectMode::Replace {
                None
            } else {
                Some(ed.selection.mask.clone())
            };
            ed.drag = Some(Drag {
                kind: DragKind::Lasso,
                start: (x, y),
                last: (x, y),
                start_pan,
                start_screen: (sx, sy),
                lasso: vec![(x, y)],
                layer_snapshot: None,
                recorded: true,
                shift,
                alt,
                move_mask: None,
                object: None,
                obj_start: (0, 0),
                base_mask: base,
            });
        }
        Tool::Wand => {
            if x >= 0 && y >= 0 && ed.in_bounds(x, y) {
                let mask = engine::magic_wand(
                    &ed.doc,
                    x as usize,
                    y as usize,
                    ed.opts.tolerance,
                    ed.opts.contiguous,
                );
                let mut mask = mask;
                feather_mask(&mut mask, ed.doc.width, ed.doc.height, ed.opts.feather);
                let mode = ed.opts.select_mode;
                ed.commit_mask(mask, mode);
            }
            drop(ed);
            ctx.bump();
        }
        Tool::Object => {
            if x >= 0 && y >= 0 && ed.in_bounds(x, y) {
                let mut mask =
                    engine::object_select(&ed.doc, x as usize, y as usize, ed.opts.tolerance);
                feather_mask(&mut mask, ed.doc.width, ed.doc.height, ed.opts.feather);
                let mode = ed.opts.select_mode;
                ed.commit_mask(mask, mode);
            }
            drop(ed);
            ctx.bump();
        }
        Tool::Eyedropper => {
            if x >= 0 && y >= 0 && ed.in_bounds(x, y) {
                let c = ed.doc.composite(x as usize, y as usize).unwrap_or_default();
                if c.a > 0 {
                    ed.opts.fg = c.fg;
                    ed.opts.ch = c.ch;
                }
                ed.status = format!("Tomado: '{}' {}", c.ch, engine::hex(c.fg));
            }
            drop(ed);
            ctx.bump();
        }
    }
}

pub fn on_move(ctx: &Ctx, sx: f32, sy: f32) {
    let mut ed = ctx.ed.borrow_mut();
    let (x, y) = ed.screen_to_cell(sx, sy);
    let in_bounds = ed.in_bounds(x, y);
    ed.hover = if in_bounds {
        Some((x as usize, y as usize))
    } else {
        None
    };
    let Some((kind, start, last, start_pan, start_screen)) = ed
        .drag
        .as_ref()
        .map(|d| (d.kind, d.start, d.last, d.start_pan, d.start_screen))
    else {
        drop(ed);
        ctx.schedule_redraw();
        return;
    };
    match kind {
        DragKind::Pan => {
            let dx = sx - start_screen.0;
            let dy = sy - start_screen.1;
            ed.view.pan_x = start_pan.0 + dx;
            ed.view.pan_y = start_pan.1 + dy;
            if let Some(d) = ed.drag.as_mut() {
                d.last = (x, y);
            }
        }
        DragKind::Pencil | DragKind::Eraser => {
            if last != (x, y) {
                paint_line(&mut ed, last.0, last.1, x, y, kind == DragKind::Eraser);
                if let Some(d) = ed.drag.as_mut() {
                    d.last = (x, y);
                }
            }
        }
        DragKind::Shape | DragKind::Gradient => {
            if let Some(d) = ed.drag.as_mut() {
                d.last = (x, y);
            }
        }
        DragKind::SelectRect => {
            if let Some(d) = ed.drag.as_mut() {
                d.last = (x, y);
            }
            let w = ed.doc.width;
            let h = ed.doc.height;
            let mode = ed.opts.select_mode;
            let base = ed.drag.as_ref().and_then(|d| d.base_mask.clone());
            let incoming = rect_mask(w, h, start.0, start.1, x, y);
            let mask = combine_mask(base.as_deref(), &incoming, mode);
            ed.selection.mask = mask;
            ed.selection.active = true;
        }
        DragKind::Lasso => {
            if let Some(d) = ed.drag.as_mut() {
                d.last = (x, y);
                if d.lasso.last().map(|p| p.0 != x || p.1 != y).unwrap_or(true) {
                    d.lasso.push((x, y));
                }
            }
            let w = ed.doc.width;
            let h = ed.doc.height;
            let mode = ed.opts.select_mode;
            let base = ed.drag.as_ref().and_then(|d| d.base_mask.clone());
            let points = ed
                .drag
                .as_ref()
                .map(|d| d.lasso.clone())
                .unwrap_or_default();
            let incoming = lasso_mask(w, h, &points);
            let mask = combine_mask(base.as_deref(), &incoming, mode);
            ed.selection.mask = mask;
            ed.selection.active = true;
        }
        DragKind::Move => {
            let dx = x - start.0;
            let dy = y - start.1;
            let (snapshot, mask, alt) = ed
                .drag
                .as_ref()
                .map(|d| (d.layer_snapshot.clone(), d.move_mask.clone(), d.alt))
                .unwrap_or_default();
            if let Some(snapshot) = snapshot {
                ed.shift_cells(dx, dy, &snapshot, mask.as_deref(), alt);
                if let Some(d) = ed.drag.as_mut() {
                    d.last = (x, y);
                }
            }
        }
        DragKind::AnimMove => {
            if let Some((index, drag_start, obj_start)) = ed
                .drag
                .as_ref()
                .and_then(|d| d.object.map(|i| (i, d.start, d.obj_start)))
            {
                let frame = ed.anim_frame;
                let nx = obj_start.0 + (x - drag_start.0);
                let ny = obj_start.1 + (y - drag_start.1);
                if let Some(object) = ed.anim.as_mut().and_then(|a| a.objects.get_mut(index)) {
                    let mut key = object.sample(frame);
                    key.frame = frame;
                    key.x = nx;
                    key.y = ny;
                    object.set_key(key);
                }
                let composed = ed.anim.as_ref().map(|a| (a.compose(frame), a.cols, a.rows));
                if let Some((cells, cols, rows)) = composed {
                    if ed.doc.width == cols && ed.doc.height == rows {
                        if let Some(layer) = ed.doc.active_layer_mut() {
                            layer.cells = cells;
                        }
                    }
                }
                if let Some(d) = ed.drag.as_mut() {
                    d.last = (x, y);
                }
            }
        }
        DragKind::Eyedropper => {}
    }
    drop(ed);
    ctx.schedule_redraw();
}

pub fn on_up(ctx: &Ctx, sx: f32, sy: f32) {
    let mut ed = ctx.ed.borrow_mut();
    let (x, y) = ed.screen_to_cell(sx, sy);
    if let Some(drag) = ed.drag.take() {
        match drag.kind {
            DragKind::Shape => {
                apply_shape(&mut ed, drag.start.0, drag.start.1, x, y);
                ed.status = format!("{} dibujada", ed.opts.shape.label());
            }
            DragKind::Gradient => {
                apply_gradient(&mut ed, drag.start.0, drag.start.1, x, y);
                ed.status = "Degradado aplicado".into();
            }
            DragKind::SelectRect | DragKind::Lasso => {
                let n = ed.selection.mask.iter().filter(|v| **v > 0).count();
                ed.status = format!("Selección: {n} celdas");
            }
            DragKind::Move => {
                ed.status = if drag.move_mask.is_some() {
                    if drag.alt {
                        "Selección duplicada".into()
                    } else {
                        "Selección movida".into()
                    }
                } else {
                    "Capa movida".into()
                };
            }
            DragKind::AnimMove => {
                ed.status = "Objeto movido".into();
            }
            DragKind::Pencil | DragKind::Eraser => {
                // Completa solo el último tramo (del último punto pintado al
                // punto de soltado). Repintar desde el inicio cerraba los trazos
                // abiertos (una C se convertía en O).
                paint_line(
                    &mut ed,
                    drag.last.0,
                    drag.last.1,
                    x,
                    y,
                    drag.kind == DragKind::Eraser,
                );
            }
            _ => {}
        }
    }
    ed.hover = if ed.in_bounds(x, y) {
        Some((x as usize, y as usize))
    } else {
        None
    };
    drop(ed);
    ctx.bump();
}

pub fn on_hover(ctx: &Ctx, x: i32, y: i32) {
    let should = {
        let mut ed = ctx.ed.borrow_mut();
        let next = if ed.in_bounds(x, y) {
            Some((x as usize, y as usize))
        } else {
            None
        };
        if ed.hover != next {
            ed.hover = next;
            true
        } else {
            false
        }
    };
    if should {
        ctx.schedule_redraw();
    }
}
