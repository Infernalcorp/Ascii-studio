//! Línea de tiempo de vídeo: clips que referencian fotogramas de un vídeo
//! importado. Permite mover clips, recortar sus extremos y dividirlos con `S`,
//! como en un editor tipo CapCut.

use serde::{Deserialize, Serialize};

use crate::model::Rgb;
use crate::scene::{insert_key, remove_key, sample_transform, Transform, TransformKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskShape {
    Ellipse,
    Rect,
}

impl MaskShape {
    pub fn label(self) -> &'static str {
        match self {
            MaskShape::Ellipse => "Elipse",
            MaskShape::Rect => "Rectángulo",
        }
    }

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
            }],
            next_id: 2,
            snap: true,
        }
    }

    /// Longitud total de la composición (incluye huecos).
    pub fn len(&self) -> usize {
        self.clips.iter().map(TimelineClip::end).max().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Fotograma del vídeo fuente que corresponde a una posición del timeline.
    pub fn source_frame(&self, position: usize) -> Option<usize> {
        for clip in &self.clips {
            if position >= clip.start && position < clip.end() {
                let offset = position - clip.start;
                return Some((clip.source_in + offset).min(clip.source_len - 1));
            }
        }
        None
    }

    pub fn clip_index_at(&self, position: usize) -> Option<usize> {
        self.clips
            .iter()
            .position(|clip| position >= clip.start && position < clip.end())
    }

    /// Divide el clip que contiene `position` (sin incluir sus bordes).
    pub fn split_at(&mut self, position: usize) -> Option<usize> {
        let index = self
            .clips
            .iter()
            .position(|clip| position > clip.start && position < clip.end())?;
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

    /// Mueve el clip `index` `delta` fotogramas (sin salir de 0).
    pub fn move_clip(&mut self, index: usize, delta: i32) {
        if let Some(clip) = self.clips.get_mut(index) {
            let start = (clip.start as i32 + delta).max(0) as usize;
            clip.start = start;
        }
    }

    /// Recorta el borde izquierdo `delta` fotogramas.
    pub fn trim_start(&mut self, index: usize, delta: i32) {
        if let Some(clip) = self.clips.get_mut(index) {
            let max_delta = clip.length.saturating_sub(1) as i32;
            let min_delta = -(clip.source_in as i32);
            let delta = delta.clamp(min_delta, max_delta);
            if delta >= 0 {
                let d = delta as usize;
                clip.start += d;
                clip.source_in += d;
                clip.length -= d;
            } else {
                let d = (-delta) as usize;
                clip.start = clip.start.saturating_sub(d);
                clip.source_in -= d;
                clip.length += d;
            }
        }
    }

    /// Recorta/estira el borde derecho `delta` fotogramas.
    pub fn trim_end(&mut self, index: usize, delta: i32) {
        if let Some(clip) = self.clips.get_mut(index) {
            let max_len = clip.source_len.saturating_sub(clip.source_in).max(1);
            let next = (clip.length as i32 + delta).clamp(1, max_len as i32) as usize;
            clip.length = next;
        }
    }

    pub fn total_source_frames(&self) -> usize {
        self.clips
            .iter()
            .map(|clip| clip.source_len)
            .max()
            .unwrap_or(0)
    }
}
