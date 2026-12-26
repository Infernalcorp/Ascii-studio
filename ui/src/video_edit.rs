//! Línea de tiempo de vídeo: clips que referencian fotogramas de un vídeo
//! importado. Permite mover clips, recortar sus extremos y dividirlos con `S`,
//! como en un editor tipo CapCut.

use serde::{Deserialize, Serialize};

use crate::model::{Cell, Rgb};
use crate::scene::{insert_key, remove_key, sample_transform, Transform, TransformKey};

/// Altura de cada fila de pista en el timeline (px). Debe coincidir con la UI.
pub const TRACK_ROW_H: f32 = 38.0;

/// Capa de texto renderizada como celdas.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextLayer {
    pub text: String,
    pub fg: Rgb,
    pub bg: Option<Rgb>,
    /// Escala en celdas por carácter (1 = normal).
    pub scale: usize,
}

impl Default for TextLayer {
    fn default() -> Self {
        Self {
            text: "TEXTO".into(),
            fg: [255, 255, 255],
            bg: None,
            scale: 2,
        }
    }
}

/// Origen de un clip del timeline.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub enum ClipSource {
    #[default]
    Video,
    Text(TextLayer),
    Solid(Rgb),
}

impl ClipSource {
    pub fn short(&self) -> &'static str {
        match self {
            ClipSource::Video => "",
            ClipSource::Text(_) => "TXT",
            ClipSource::Solid(_) => "SOLID",
        }
    }
}

/// Rasteriza texto en una rejilla de celdas (escala por bloques).
pub fn text_cells(layer: &TextLayer, cols: usize, rows: usize) -> Vec<Cell> {
    if cols == 0 || rows == 0 {
        return Vec::new();
    }
    let scale = layer.scale.clamp(1, 8);
    let small_cols = (cols / scale).max(1);
    let small_rows = (rows / scale).max(1);
    let mut small = vec![Cell::default(); small_cols * small_rows];
    let lines: Vec<&str> = if layer.text.is_empty() {
        vec![""]
    } else {
        layer.text.lines().collect()
    };
    let start_row = small_rows.saturating_sub(lines.len()) / 2;
    for (line_index, line) in lines.iter().enumerate() {
        let row = start_row + line_index;
        if row >= small_rows {
            break;
        }
        let chars: Vec<char> = line.chars().collect();
        let start_col = small_cols.saturating_sub(chars.len()) / 2;
        for (char_index, ch) in chars.iter().enumerate() {
            let col = start_col + char_index;
            if col >= small_cols {
                break;
            }
            if *ch == ' ' {
                continue;
            }
            small[row * small_cols + col] = Cell {
                ch: *ch,
                fg: layer.fg,
                bg: layer.bg.unwrap_or([0, 0, 0]),
                a: 255,
                ba: if layer.bg.is_some() { 255 } else { 0 },
            };
        }
    }
    if scale == 1 {
        return small;
    }
    let mut full = vec![Cell::default(); cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            let sx = (x / scale).min(small_cols - 1);
            let sy = (y / scale).min(small_rows - 1);
            full[y * cols + x] = small[sy * small_cols + sx];
        }
    }
    full
}

/// Rellena la rejilla con un color sólido.
pub fn solid_cells(color: Rgb, cols: usize, rows: usize) -> Vec<Cell> {
    vec![
        Cell {
            ch: ' ',
            fg: color,
            bg: color,
            // a > 0 para que las transformaciones conserven la celda.
            a: 1,
            ba: 255,
        };
        cols * rows
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskShape {
    Ellipse,
    Rect,
}

impl MaskShape {
    pub fn from_index(index: i32) -> Self {
        if index == 1 {
            MaskShape::Rect
        } else {
            MaskShape::Ellipse
        }
    }

    pub fn index(self) -> i32 {
        match self {
            MaskShape::Ellipse => 0,
            MaskShape::Rect => 1,
        }
    }
}

/// Máscara normalizada (0..1) relativa al fotograma del clip.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ClipMask {
    pub enabled: bool,
    pub shape: MaskShape,
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
    /// Suavizado del borde, 0..0.9.
    pub feather: f32,
}

impl Default for ClipMask {
    fn default() -> Self {
        Self {
            enabled: false,
            shape: MaskShape::Ellipse,
            cx: 0.5,
            cy: 0.5,
            rx: 0.35,
            ry: 0.35,
            feather: 0.15,
        }
    }
}

impl ClipMask {
    /// Opacidad de la máscara en una celda (0 fuera, 1 dentro).
    pub fn alpha_at(&self, x: usize, y: usize, cols: usize, rows: usize) -> f32 {
        if !self.enabled || cols == 0 || rows == 0 {
            return 1.0;
        }
        let nx = (x as f32 + 0.5) / cols as f32;
        let ny = (y as f32 + 0.5) / rows as f32;
        let dx = (nx - self.cx) / self.rx.max(0.001);
        let dy = (ny - self.cy) / self.ry.max(0.001);
        let distance = match self.shape {
            MaskShape::Rect => dx.abs().max(dy.abs()),
            MaskShape::Ellipse => (dx * dx + dy * dy).sqrt(),
        };
        let feather = self.feather.clamp(0.0, 0.9);
        let inner = 1.0 - feather;
        if distance <= inner {
            1.0
        } else if distance >= 1.0 {
            0.0
        } else {
            (1.0 - distance) / (1.0 - inner).max(0.001)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipEffectKind {
    None,
    GrowIn,
    Pulse,
    Dissolve,
}

impl ClipEffectKind {
    pub fn label(self) -> &'static str {
        match self {
            ClipEffectKind::None => "Sin efecto",
            ClipEffectKind::GrowIn => "GrowIn (entrada)",
            ClipEffectKind::Pulse => "Pulse (latido)",
            ClipEffectKind::Dissolve => "Dissolve (partículas)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            ClipEffectKind::None => "",
            ClipEffectKind::GrowIn => "GROW",
            ClipEffectKind::Pulse => "PULSE",
            ClipEffectKind::Dissolve => "DISSOLVE",
        }
    }

    pub fn from_index(index: i32) -> Self {
        match index {
            1 => ClipEffectKind::GrowIn,
            2 => ClipEffectKind::Pulse,
            3 => ClipEffectKind::Dissolve,
            _ => ClipEffectKind::None,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            ClipEffectKind::None => 0,
            ClipEffectKind::GrowIn => 1,
            ClipEffectKind::Pulse => 2,
            ClipEffectKind::Dissolve => 3,
        }
    }
}

/// Efecto dinámico aplicado al clip (relativo a su inicio).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ClipEffect {
    pub kind: ClipEffectKind,
    /// Entrada en fotogramas (GrowIn/Dissolve) o periodo del pulso.
    pub duration: usize,
    /// Intensidad 0..1.
    pub strength: f32,
    /// Semilla de las partículas de Dissolve.
    pub seed: u32,
}

impl Default for ClipEffect {
    fn default() -> Self {
        Self {
            kind: ClipEffectKind::None,
            duration: 8,
            strength: 0.6,
            seed: 7,
        }
    }
}

impl ClipEffect {
    pub fn is_active(&self) -> bool {
        self.kind != ClipEffectKind::None
    }

    /// Progreso de entrada 0..1 con suavizado.
    fn entry_progress(&self, relative: usize) -> f32 {
        let duration = self.duration.max(1) as f32;
        let t = ((relative as f32 + 1.0) / duration).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }

    /// Escala adicional que aplica el efecto en un fotograma relativo.
    pub fn scale_at(&self, relative: usize) -> f32 {
        match self.kind {
            ClipEffectKind::GrowIn => self.entry_progress(relative).max(0.001),
            ClipEffectKind::Pulse => {
                let period = self.duration.max(2) as f32;
                let phase = std::f32::consts::TAU * relative as f32 / period;
                1.0 + self.strength.clamp(0.0, 1.0) * 0.25 * phase.sin()
            }
            _ => 1.0,
        }
    }

    /// Multiplicador de opacidad que aplica el efecto.
    pub fn alpha_at(&self, relative: usize) -> f32 {
        match self.kind {
            ClipEffectKind::GrowIn => self.entry_progress(relative),
            _ => 1.0,
        }
    }

    /// Fracción de celdas ocultas (Dissolve) en un fotograma relativo.
    pub fn dissolve_at(&self, relative: usize) -> f32 {
        if self.kind != ClipEffectKind::Dissolve {
            return 0.0;
        }
        let progress = self.entry_progress(relative);
        (1.0 - progress) * self.strength.clamp(0.0, 1.0)
    }
}

/// Ruido determinista por celda para las partículas de Dissolve.
pub fn dissolve_noise(x: usize, y: usize, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65_535.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimelineClip {
    pub id: u64,
    pub name: String,
    /// Fotograma de la composición donde empieza el clip.
    pub start: usize,
    /// Primer fotograma del vídeo fuente que usa el clip.
    pub source_in: usize,
    /// Longitud del clip en fotogramas de la composición.
    pub length: usize,
    /// Fotogramas disponibles en el vídeo fuente.
    pub source_len: usize,
    /// Keyframes de transformación relativos al inicio del clip.
    pub transform: Vec<TransformKey>,
    /// Máscara aplicada al clip.
    pub mask: ClipMask,
    /// Fondo sólido del clip (rellena el lienzo detrás).
    pub bg: Option<Rgb>,
    /// Efecto dinámico de entrada/latido/partículas.
    #[serde(default)]
    pub effect: ClipEffect,
    /// Pista del timeline (0 = base, mayor = encima).
    #[serde(default)]
    pub track: usize,
    /// Origen del clip: vídeo importado, texto o color sólido.
    #[serde(default)]
    pub source: ClipSource,
}

impl TimelineClip {
    pub fn end(&self) -> usize {
        self.start + self.length
    }

    pub fn transform_at(&self, relative: usize) -> Transform {
        sample_transform(&self.transform, relative)
    }

    pub fn set_transform_key(&mut self, relative: usize, transform: Transform) {
        insert_key(
            &mut self.transform,
            TransformKey {
                frame: relative,
                transform,
            },
        );
    }

    pub fn remove_transform_key(&mut self, relative: usize) -> bool {
        remove_key(&mut self.transform, relative)
    }

    pub fn has_transform_key(&self, relative: usize) -> bool {
        self.transform
            .binary_search_by_key(&relative, |key| key.frame)
            .is_ok()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timeline {
    pub clips: Vec<TimelineClip>,
    pub next_id: u64,
    pub snap: bool,
    /// Número de pistas (0 = base, la última se dibuja encima).
    #[serde(default = "default_tracks")]
    pub tracks: usize,
}

fn default_tracks() -> usize {
    1
}

impl Timeline {
    pub fn new(name: &str, source_len: usize) -> Self {
        let source_len = source_len.max(1);
        Self {
            clips: vec![TimelineClip {
                id: 1,
                name: name.to_string(),
                start: 0,
                source_in: 0,
                length: source_len,
                source_len,
                transform: Vec::new(),
                mask: ClipMask::default(),
                bg: None,
                effect: ClipEffect::default(),
                track: 0,
                source: ClipSource::Video,
            }],
            next_id: 2,
            snap: true,
            tracks: 1,
        }
    }

    /// Longitud total de la composición (incluye huecos).
    pub fn len(&self) -> usize {
        self.clips.iter().map(TimelineClip::end).max().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Índices de los clips presentes en `position`, de abajo (pista 0) arriba.
    pub fn clips_at(&self, position: usize) -> Vec<usize> {
        let mut indices: Vec<usize> = self
            .clips
            .iter()
            .enumerate()
            .filter(|(_, clip)| position >= clip.start && position < clip.end())
            .map(|(index, _)| index)
            .collect();
        indices.sort_by_key(|&index| {
            let clip = &self.clips[index];
            (clip.track, clip.id)
        });
        indices
    }

    /// Añade una pista vacía encima y devuelve su índice.
    pub fn add_track(&mut self) -> usize {
        self.tracks = (self.tracks + 1).min(8);
        self.tracks - 1
    }

    /// Asigna un clip a una pista existente.
    pub fn set_clip_track(&mut self, index: usize, track: usize) -> bool {
        let track = track.min(self.tracks.saturating_sub(1));
        match self.clips.get_mut(index) {
            Some(clip) if clip.track != track => {
                clip.track = track;
                true
            }
            _ => false,
        }
    }

    /// Añade un clip (texto, sólido o vídeo) y devuelve su índice.
    pub fn add_clip(
        &mut self,
        name: String,
        source: ClipSource,
        start: usize,
        length: usize,
        track: usize,
    ) -> usize {
        let length = length.max(1);
        let id = self.next_id;
        self.next_id += 1;
        let track = track.min(self.tracks.saturating_sub(1));
        self.clips.push(TimelineClip {
            id,
            name,
            start,
            source_in: 0,
            length,
            source_len: 300,
            transform: Vec::new(),
            mask: ClipMask::default(),
            bg: None,
            effect: ClipEffect::default(),
            track,
            source,
        });
        self.clips.len() - 1
    }

    /// Divide el clip que contiene `position` (sin incluir sus bordes).
    pub fn split_at(&mut self, position: usize) -> Option<usize> {
        let index = self.clips_at(position).into_iter().rev().find(|&index| {
            position > self.clips[index].start && position < self.clips[index].end()
        })?;
        let left_len = position - self.clips[index].start;
        let mut right = self.clips[index].clone();
        right.id = self.next_id;
        self.next_id += 1;
        right.name = format!("{} (corte)", right.name);
        right.start = position;
        right.source_in += left_len;
        right.length -= left_len;
        // Reparte los keyframes entre las dos mitades.
        let left_keys = self.clips[index]
            .transform
            .iter()
            .filter(|key| key.frame <= left_len)
            .copied()
            .collect::<Vec<_>>();
        right.transform = self.clips[index]
            .transform
            .iter()
            .filter(|key| key.frame >= left_len)
            .map(|key| TransformKey {
                frame: key.frame - left_len,
                transform: key.transform,
            })
            .collect();
        self.clips[index].transform = left_keys;
        self.clips[index].length = left_len;
        let at = index + 1;
        self.clips.insert(at, right);
        Some(at)
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index < self.clips.len() {
            self.clips.remove(index);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_disabled_is_fully_visible() {
        let mask = ClipMask::default();
        assert_eq!(mask.alpha_at(0, 0, 20, 10), 1.0);
    }

    #[test]
    fn mask_ellipse_center_and_outside() {
        let mask = ClipMask {
            enabled: true,
            ..ClipMask::default()
        };
        assert!((mask.alpha_at(50, 25, 100, 50) - 1.0).abs() < 1e-4);
        assert!(mask.alpha_at(0, 0, 100, 50) < 0.01);
    }

    #[test]
    fn grow_in_scales_from_zero_to_one() {
        let fx = ClipEffect {
            kind: ClipEffectKind::GrowIn,
            duration: 4,
            strength: 0.6,
            seed: 0,
        };
        let start = fx.scale_at(0);
        assert!(start > 0.0 && start < 1.0);
        assert!((fx.alpha_at(0) - start).abs() < 1e-4);
        assert!((fx.scale_at(3) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn pulse_oscillates_around_one() {
        let fx = ClipEffect {
            kind: ClipEffectKind::Pulse,
            duration: 8,
            strength: 0.6,
            seed: 0,
        };
        assert!((fx.scale_at(0) - 1.0).abs() < 1e-4);
        assert!((fx.scale_at(2) - 1.15).abs() < 1e-3);
        assert!((fx.scale_at(6) - 0.85).abs() < 1e-3);
    }

    #[test]
    fn dissolve_fades_in_over_duration() {
        let fx = ClipEffect {
            kind: ClipEffectKind::Dissolve,
            duration: 4,
            strength: 1.0,
            seed: 7,
        };
        assert!(fx.dissolve_at(0) > 0.3);
        assert!(fx.dissolve_at(0) > fx.dissolve_at(2));
        assert_eq!(fx.dissolve_at(3), 0.0);
        let n = dissolve_noise(3, 4, 7);
        assert!((0.0..=1.0).contains(&n));
        assert_eq!(n, dissolve_noise(3, 4, 7));
    }

    #[test]
    fn text_cells_centers_glyph() {
        let text = TextLayer {
            text: "A".into(),
            scale: 1,
            ..TextLayer::default()
        };
        let cells = text_cells(&text, 11, 3);
        let cell = cells[1 * 11 + 5];
        assert_eq!(cell.ch, 'A');
        assert_eq!(cell.a, 255);
    }

    #[test]
    fn solid_cells_fill_with_color() {
        let cells = solid_cells([10, 20, 30], 4, 3);
        assert_eq!(cells.len(), 12);
        assert!(cells
            .iter()
            .all(|c| c.bg == [10, 20, 30] && c.ba == 255 && c.a > 0));
    }

    #[test]
    fn timeline_split_distributes_frames_and_keys() {
        let mut timeline = Timeline::new("v", 10);
        timeline.clips[0].set_transform_key(
            6,
            Transform {
                scale_x: 1.5,
                ..Default::default()
            },
        );
        let right = timeline.split_at(4).expect("split");
        assert_eq!(timeline.clips.len(), 2);
        assert_eq!(timeline.clips[0].length, 4);
        assert_eq!(timeline.clips[1].start, 4);
        assert_eq!(timeline.clips[1].length, 6);
        assert_eq!(timeline.clips[1].source_in, 4);
        assert_eq!(right, 1);
        assert_eq!(timeline.clips[1].transform[0].frame, 2);
    }

    #[test]
    fn timeline_clips_compose_bottom_to_top() {
        let mut timeline = Timeline::new("v", 10);
        let text = timeline.add_clip("t".into(), ClipSource::Text(TextLayer::default()), 0, 10, 0);
        timeline.add_track();
        let solid = timeline.add_clip("s".into(), ClipSource::Solid([1, 2, 3]), 0, 10, 1);
        assert_eq!(timeline.clips_at(5), vec![0, text, solid]);
        // La pista manda sobre el id: el texto (pista 0) se dibuja antes que
        // el vídeo y el sólido, que están en la pista 1.
        timeline.set_clip_track(0, 1);
        assert_eq!(timeline.clips_at(5), vec![text, 0, solid]);
        assert_eq!(timeline.clips_at(99), Vec::<usize>::new());
    }
}
