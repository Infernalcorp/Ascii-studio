//! Transformaciones geométricas animables para capas/clips de vídeo.
//!
//! La transformación se aplica sobre la rejilla de celdas (no sobre los píxeles):
//! cada celda destino muestrea la celda fuente con la matriz inversa. Así se
//! consigue squash horizontal, rotación y shear manteniendo el ASCII nítido.

use serde::{Deserialize, Serialize};

use crate::model::Cell;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Transform {
    /// Desplazamiento en celdas.
    pub x: f32,
    pub y: f32,
    /// Escala por eje (1.0 = tamaño original).
    pub scale_x: f32,
    pub scale_y: f32,
    /// Rotación en grados.
    pub rot: f32,
    /// Cizalla horizontal (0.0 = sin cizalla).
    pub shear: f32,
    /// Opacidad 0..1.
    pub alpha: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rot: 0.0,
            shear: 0.0,
            alpha: 1.0,
        }
    }
}

impl Transform {
    pub fn is_identity(&self) -> bool {
        self.x.abs() < 0.01
            && self.y.abs() < 0.01
            && (self.scale_x - 1.0).abs() < 0.001
            && (self.scale_y - 1.0).abs() < 0.001
            && self.rot.abs() < 0.01
            && self.shear.abs() < 0.001
            && self.alpha >= 0.999
    }

    pub fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
            scale_x: a.scale_x + (b.scale_x - a.scale_x) * t,
            scale_y: a.scale_y + (b.scale_y - a.scale_y) * t,
            rot: a.rot + (b.rot - a.rot) * t,
            shear: a.shear + (b.shear - a.shear) * t,
            alpha: a.alpha + (b.alpha - a.alpha) * t,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct TransformKey {
    /// Fotograma relativo al inicio del clip.
    pub frame: usize,
    pub transform: Transform,
}

/// Interpola linealmente la transformación en un fotograma relativo.
pub fn sample_transform(keys: &[TransformKey], frame: usize) -> Transform {
    if keys.is_empty() {
        return Transform::default();
    }
    let mut previous = keys[0];
    if frame <= previous.frame {
        return previous.transform;
    }
    for key in keys.iter().skip(1) {
        if key.frame >= frame {
            let span = key.frame.saturating_sub(previous.frame).max(1) as f32;
            let t = (frame - previous.frame) as f32 / span;
            return Transform::lerp(&previous.transform, &key.transform, t);
        }
        previous = *key;
    }
    previous.transform
}

pub fn insert_key(keys: &mut Vec<TransformKey>, key: TransformKey) {
    match keys.binary_search_by_key(&key.frame, |item| item.frame) {
        Ok(index) => keys[index] = key,
        Err(index) => keys.insert(index, key),
    }
}

pub fn remove_key(keys: &mut Vec<TransformKey>, frame: usize) -> bool {
    if let Ok(index) = keys.binary_search_by_key(&frame, |item| item.frame) {
        keys.remove(index);
        true
    } else {
        false
    }
}

/// Aplica la transformación a una rejilla de celdas (nearest-neighbor).
pub fn transform_cells(src: &[Cell], cols: usize, rows: usize, t: &Transform) -> Vec<Cell> {
    if cols == 0 || rows == 0 {
        return Vec::new();
    }
    let mut out = vec![Cell::default(); cols * rows];
    if t.is_identity() {
        out.copy_from_slice(src);
        return out;
    }
    let cx = cols as f32 / 2.0;
    let cy = rows as f32 / 2.0;
    let (sin, cos) = t.rot.to_radians().sin_cos();
    // M = R * Shear * Scale
    let m00 = cos * t.scale_x;
    let m01 = (cos * t.shear - sin) * t.scale_y;
    let m10 = sin * t.scale_x;
    let m11 = (sin * t.shear + cos) * t.scale_y;
    let det = m00 * m11 - m01 * m10;
    if det.abs() < 1e-6 {
        return out;
    }
    let inv_det = 1.0 / det;
    let i00 = m11 * inv_det;
    let i01 = -m01 * inv_det;
    let i10 = -m10 * inv_det;
    let i11 = m00 * inv_det;
    // v = C + T - M*C
    let vx = cx + t.x - (m00 * cx + m01 * cy);
    let vy = cy + t.y - (m10 * cx + m11 * cy);
    let alpha = t.alpha.clamp(0.0, 1.0);

    for y in 0..rows {
        for x in 0..cols {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = px - vx;
            let dy = py - vy;
            let sx = (i00 * dx + i01 * dy).floor() as i32;
            let sy = (i10 * dx + i11 * dy).floor() as i32;
            if sx < 0 || sy < 0 || sx as usize >= cols || sy as usize >= rows {
                continue;
            }
            let cell = src[sy as usize * cols + sx as usize];
            if cell.a == 0 {
                continue;
            }
            let mut cell = cell;
            cell.a = (cell.a as f32 * alpha).round().clamp(0.0, 255.0) as u8;
            out[y * cols + x] = cell;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Cell;

    fn glyph(ch: char) -> Cell {
        Cell {
            ch,
            fg: [255, 255, 255],
            bg: [0, 0, 0],
            a: 255,
            ba: 0,
        }
    }

    #[test]
    fn default_transform_is_identity() {
        assert!(Transform::default().is_identity());
    }

    #[test]
    fn sample_transform_interpolates_linearly() {
        let keys = vec![
            TransformKey {
                frame: 0,
                transform: Transform {
                    scale_x: 0.2,
                    ..Default::default()
                },
            },
            TransformKey {
                frame: 4,
                transform: Transform {
                    scale_x: 1.0,
                    ..Default::default()
                },
            },
        ];
        assert!((sample_transform(&keys, 0).scale_x - 0.2).abs() < 1e-4);
        assert!((sample_transform(&keys, 2).scale_x - 0.6).abs() < 1e-4);
        assert!((sample_transform(&keys, 4).scale_x - 1.0).abs() < 1e-4);
        assert!((sample_transform(&keys, 9).scale_x - 1.0).abs() < 1e-4);
    }

    #[test]
    fn sample_transform_without_keys_is_identity() {
        assert!(sample_transform(&[], 3).is_identity());
    }

    #[test]
    fn transform_identity_copies_cells() {
        let src = vec![glyph('A'), Cell::default(), glyph('B'), glyph('C')];
        let out = transform_cells(&src, 2, 2, &Transform::default());
        assert_eq!(out, src);
    }

    #[test]
    fn transform_alpha_scales_cell_opacity() {
        let src = vec![glyph('A')];
        let t = Transform {
            alpha: 0.5,
            ..Default::default()
        };
        let out = transform_cells(&src, 1, 1, &t);
        assert_eq!(out[0].ch, 'A');
        assert!((out[0].a as i32 - 128).abs() <= 2);
    }

    #[test]
    fn insert_and_remove_key_sorted() {
        let mut keys = Vec::new();
        insert_key(
            &mut keys,
            TransformKey {
                frame: 5,
                transform: Transform::default(),
            },
        );
        insert_key(
            &mut keys,
            TransformKey {
                frame: 1,
                transform: Transform::default(),
            },
        );
        assert_eq!(keys.iter().map(|k| k.frame).collect::<Vec<_>>(), vec![1, 5]);
        assert!(remove_key(&mut keys, 1));
        assert!(!remove_key(&mut keys, 1));
        assert_eq!(keys.len(), 1);
    }
}
