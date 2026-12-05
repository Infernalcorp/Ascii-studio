//! Motor de animación ASCII: objetos, keyframes y animación de glifos.
//!
//! Un proyecto de animación es una lista de objetos con su arte en celdas y una
//! pista de keyframes (posición, rotación de glifo y opacidad). El fotograma se
//! compone a partir del keyframe interpolado, así que el resto del editor
//! (render, zoom, exportadores) sigue trabajando con un `Doc` normal.
//!
//! El efecto estrella son los *glifos animados*: en cada fotograma la celda
//! cambia de símbolo entre variantes equivalentes (`/` → `\` → `|` → `-`). Eso
//! es lo que da el brillo y la rotación que se ve en las referencias.

use serde::{Deserialize, Serialize};

use crate::model::{Cell, Rgb, BLACK};

/// Modo de animación de los glifos de un objeto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlyphMode {
    /// Sin animación: cada celda conserva su carácter.
    Static,
    /// Cada celda elige una variante distinta por fotograma (efecto de brillo).
    Shuffle,
    /// Rota el glifo 90° por paso (`/` → `\` → `-` → `|`).
    Spin,
    /// Rotación en olas: el paso depende de la posición horizontal.
    Wave,
    /// Las variantes caen en vertical como lluvia.
    Rain,
    /// Parpadeo aleatorio: algunas celdas se apagan o cambian.
    Flicker,
}

impl GlyphMode {
    pub const ALL: [GlyphMode; 6] = [
        GlyphMode::Static,
        GlyphMode::Shuffle,
        GlyphMode::Spin,
        GlyphMode::Wave,
        GlyphMode::Rain,
        GlyphMode::Flicker,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GlyphMode::Static => "Fijo",
            GlyphMode::Shuffle => "Mezclar",
            GlyphMode::Spin => "Girar",
            GlyphMode::Wave => "Ola",
            GlyphMode::Rain => "Lluvia",
            GlyphMode::Flicker => "Parpadeo",
        }
    }

    pub fn from_label(label: &str) -> Self {
        match label.to_ascii_lowercase().as_str() {
            "mezclar" | "shuffle" => GlyphMode::Shuffle,
            "girar" | "spin" => GlyphMode::Spin,
            "ola" | "wave" => GlyphMode::Wave,
            "lluvia" | "rain" => GlyphMode::Rain,
            "parpadeo" | "flicker" => GlyphMode::Flicker,
            _ => GlyphMode::Static,
        }
    }

    pub fn index(self) -> i32 {
        GlyphMode::ALL.iter().position(|m| *m == self).unwrap_or(0) as i32
    }
}

/// Animación de glifos aplicada a todas las celdas de un objeto.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlyphAnim {
    pub mode: GlyphMode,
    /// Conjunto de caracteres entre los que se elige (solo Shuffle/Rain/Flicker).
    pub variants: Vec<char>,
    /// Velocidad de la animación (1.0 = un paso por fotograma).
    pub speed: f32,
    /// Semilla para que dos objetos no se muevan exactamente igual.
    pub seed: u32,
}

impl Default for GlyphAnim {
    fn default() -> Self {
        Self {
            mode: GlyphMode::Shuffle,
            variants: vec!['/', '\\', '|', '-'],
            speed: 1.0,
            seed: 1,
        }
    }
}

impl GlyphAnim {
    pub fn new(mode: GlyphMode, variants: Vec<char>, speed: f32) -> Self {
        let variants = if variants.is_empty() {
            vec!['/', '\\', '|', '-']
        } else {
            variants
        };
        Self {
            mode,
            variants,
            speed: speed.max(0.0),
            seed: 1,
        }
    }

    /// Glifo visible de una celda en un fotograma concreto.
    pub fn glyph_at(&self, ch: char, frame: usize, x: usize, y: usize) -> char {
        match self.mode {
            GlyphMode::Static => ch,
            GlyphMode::Shuffle => {
                if self.variants.is_empty() || !self.variants.contains(&ch) {
                    return ch;
                }
                let phase = (frame as f32 * self.speed.max(0.0)).floor() as u32;
                let h = hash(x as u32, y as u32, self.seed);
                self.variants[(h.wrapping_add(phase) as usize) % self.variants.len()]
            }
            GlyphMode::Spin => {
                let steps = (frame as f32 * self.speed.max(0.0)) as i32;
                rotate_glyph(ch, steps)
            }
            GlyphMode::Wave => {
                let wave = (x as f32 * 0.45 - frame as f32 * self.speed.max(0.0) * 0.35).sin();
                rotate_glyph(ch, if wave >= 0.0 { 1 } else { 3 })
            }
            GlyphMode::Rain => {
                if self.variants.is_empty() || !self.variants.contains(&ch) {
                    return ch;
                }
                let len = self.variants.len() as i32;
                let idx = (y as i32 + (frame as f32 * self.speed.max(0.0)) as i32).rem_euclid(len);
                self.variants[idx as usize]
            }
            GlyphMode::Flicker => {
                if self.variants.is_empty() || !self.variants.contains(&ch) {
                    return ch;
                }
                let h = hash(x as u32, y as u32, self.seed ^ frame as u32);
                if h.is_multiple_of(11) {
                    ' '
                } else {
                    self.variants[(h as usize) % self.variants.len()]
                }
            }
        }
    }
}

/// Un keyframe de objeto. `rot` son pasos de 90° aplicados a los glifos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub frame: usize,
    pub x: i32,
    pub y: i32,
    pub rot: i32,
    pub alpha: u8,
}

impl Key {
    pub fn new(frame: usize, x: i32, y: i32) -> Self {
        Self {
            frame,
            x,
            y,
            rot: 0,
            alpha: 255,
        }
    }
}

/// Un objeto animable: arte propio + keyframes + animación de glifos.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimObject {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    /// Arte local del objeto. Las celdas vacías no se dibujan.
    pub art: Vec<Vec<Cell>>,
    /// Keyframes ordenados por fotograma. Si está vacío se usa el ancla.
    pub keys: Vec<Key>,
    pub glyph: GlyphAnim,
    /// Desplazamiento automático por fotograma cuando no hay keyframes.
    pub drift: (f32, f32),
}

impl AnimObject {
    pub fn new(id: u64, name: impl Into<String>, art: Vec<Vec<Cell>>) -> Self {
        Self {
            id,
            name: name.into(),
            visible: true,
            art,
            keys: Vec::new(),
            glyph: GlyphAnim::default(),
            drift: (0.0, 0.0),
        }
    }

    pub fn art_size(&self) -> (usize, usize) {
        let w = self.art.iter().map(|row| row.len()).max().unwrap_or(0);
        (w, self.art.len())
    }

    /// Posición y opacidad interpoladas para un fotograma.
    pub fn sample(&self, frame: usize) -> Key {
        if self.keys.is_empty() {
            return Key {
                frame,
                x: (self.drift.0 * frame as f32).round() as i32,
                y: (self.drift.1 * frame as f32).round() as i32,
                rot: 0,
                alpha: 255,
            };
        }
        let mut prev = 0usize;
        for (i, k) in self.keys.iter().enumerate() {
            if k.frame <= frame {
                prev = i;
            } else {
                break;
            }
        }
        let a = self.keys[prev];
        let next = self.keys.get(prev + 1).copied();
        let Some(b) = next else {
            return a;
        };
        if frame <= a.frame {
            return a;
        }
        if b.frame <= a.frame {
            return b;
        }
        let t = (frame - a.frame) as f32 / (b.frame - a.frame) as f32;
        Key {
            frame,
            x: a.x + ((b.x - a.x) as f32 * t).round() as i32,
            y: a.y + ((b.y - a.y) as f32 * t).round() as i32,
            rot: a.rot,
            alpha: (a.alpha as f32 + (b.alpha as f32 - a.alpha as f32) * t).round() as u8,
        }
    }

    /// Inserta o reemplaza el keyframe de ese fotograma.
    pub fn set_key(&mut self, key: Key) {
        match self.keys.binary_search_by_key(&key.frame, |k| k.frame) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }

    pub fn remove_key(&mut self, frame: usize) -> bool {
        if let Ok(i) = self.keys.binary_search_by_key(&frame, |k| k.frame) {
            self.keys.remove(i);
            true
        } else {
            false
        }
    }

    pub fn key_at(&self, frame: usize) -> Option<Key> {
        self.keys
            .binary_search_by_key(&frame, |k| k.frame)
            .ok()
            .map(|i| self.keys[i])
    }

    pub fn has_key_at(&self, frame: usize) -> bool {
        self.keys.binary_search_by_key(&frame, |k| k.frame).is_ok()
    }

    /// Celdas del objeto ya colocadas en la rejilla del proyecto.
    pub fn render_into(
        &self,
        frame: usize,
        cols: usize,
        rows: usize,
        out: &mut [Cell],
    ) -> (i32, i32, i32, i32) {
        let key = self.sample(frame);
        let (w, h) = self.art_size();
        for (ly, row) in self.art.iter().enumerate() {
            for (lx, cell) in row.iter().enumerate() {
                if cell.a == 0 || cell.ch == ' ' {
                    continue;
                }
                let gx = key.x + lx as i32;
                let gy = key.y + ly as i32;
                if gx < 0 || gy < 0 || gx as usize >= cols || gy as usize >= rows {
                    continue;
                }
                let mut c = *cell;
                let animated = self.glyph.glyph_at(cell.ch, frame, lx, ly);
                c.ch = rotate_glyph(animated, key.rot);
                c.a = ((c.a as u32 * key.alpha as u32 + 127) / 255) as u8;
                if c.a > 0 {
                    out[gy as usize * cols + gx as usize] = c;
                }
            }
        }
        (key.x, key.y, w as i32, h as i32)
    }
}

/// Proyecto de animación completo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimDoc {
    pub name: String,
    pub cols: usize,
    pub rows: usize,
    pub fps: f64,
    pub frames: usize,
    pub bg: Rgb,
    pub objects: Vec<AnimObject>,
    pub next_id: u64,
}

impl AnimDoc {
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(8);
        let rows = rows.max(8);
        Self {
            name: "Animación".into(),
            cols,
            rows,
            fps: 10.0,
            frames: 30,
            bg: BLACK,
            objects: Vec::new(),
            next_id: 1,
        }
    }

    pub fn len(&self) -> usize {
        self.frames.max(1)
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    pub fn add_object(&mut self, mut object: AnimObject) -> usize {
        object.id = self.next_id;
        self.next_id += 1;
        self.objects.push(object);
        self.objects.len() - 1
    }

    pub fn object_index(&self, id: u64) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

    /// Compone el fotograma completo (de abajo arriba) en una rejilla de celdas.
    pub fn compose(&self, frame: usize) -> Vec<Cell> {
        let mut out = vec![Cell::default(); self.cols * self.rows];
        for object in &self.objects {
            if !object.visible {
                continue;
            }
            object.render_into(frame, self.cols, self.rows, &mut out);
        }
        out
    }

    /// Rectángulo visible del objeto en el fotograma actual.
    pub fn object_bounds(&self, index: usize, frame: usize) -> Option<(i32, i32, i32, i32)> {
        let object = self.objects.get(index)?;
        let key = object.sample(frame);
        let (w, h) = object.art_size();
        Some((key.x, key.y, w as i32, h as i32))
    }

    /// Índice del objeto (el de más arriba) que ocupa una celda.
    pub fn hit_test(&self, x: i32, y: i32, frame: usize) -> Option<usize> {
        for (index, object) in self.objects.iter().enumerate().rev() {
            if !object.visible {
                continue;
            }
            let key = object.sample(frame);
            let lx = x - key.x;
            let ly = y - key.y;
            if lx < 0 || ly < 0 {
                continue;
            }
            let Some(row) = object.art.get(ly as usize) else {
                continue;
            };
            let Some(cell) = row.get(lx as usize) else {
                continue;
            };
            if cell.a > 0 && cell.ch != ' ' {
                return Some(index);
            }
        }
        None
    }
}

/// Rota un glifo 90° por paso usando familias de símbolos equivalentes.
pub fn rotate_glyph(ch: char, steps: i32) -> char {
    const LINE: [char; 4] = ['/', '-', '\\', '|'];
    const CORNER: [char; 4] = ['◤', '◥', '◢', '◣'];
    const ARROW: [char; 4] = ['>', 'v', '<', '^'];
    const BLOCK: [char; 4] = ['▁', '▃', '▅', '▇'];
    const BRACKET: [char; 4] = ['(', ')', '[', ']'];

    let groups: [&[char; 4]; 5] = [&LINE, &CORNER, &ARROW, &BLOCK, &BRACKET];
    for group in groups {
        if let Some(base) = group.iter().position(|c| *c == ch) {
            let step = steps.rem_euclid(4) as usize;
            return group[(base + step) % 4];
        }
    }
    ch
}

/// Hash barato y determinista para animar celdas sin guardar estado.
fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// Asset integrado en el binario. Se carga desde `ui/assets/anim/*.json`.
#[derive(Clone, Debug)]
pub struct AnimAsset {
    pub id: String,
    pub name: String,
    pub art: Vec<Vec<Cell>>,
    pub glyph: GlyphAnim,
    pub drift: (f32, f32),
}

#[derive(Deserialize)]
struct AssetSpec {
    id: String,
    name: String,
    art: Vec<String>,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default = "default_speed")]
    speed: f32,
    #[serde(default)]
    drift: Option<[f32; 2]>,
}

fn default_color() -> String {
    "#e8e8e8".into()
}

fn default_speed() -> f32 {
    1.0
}

fn parse_asset(json: &str) -> Option<AnimAsset> {
    let spec: AssetSpec = serde_json::from_str(json).ok()?;
    let color = crate::engine::parse_hex(&spec.color).unwrap_or([232, 232, 232]);
    let art = spec
        .art
        .iter()
        .map(|line| {
            line.chars()
                .map(|ch| {
                    if ch == ' ' {
                        Cell::default()
                    } else {
                        Cell::glyph(ch, color)
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let variants = spec
        .variants
        .unwrap_or_default()
        .iter()
        .filter_map(|s| s.chars().next())
        .collect::<Vec<_>>();
    let mode = GlyphMode::from_label(spec.mode.as_deref().unwrap_or("shuffle"));
    Some(AnimAsset {
        id: spec.id,
        name: spec.name,
        art,
        glyph: GlyphAnim::new(mode, variants, spec.speed),
        drift: spec.drift.map(|d| (d[0], d[1])).unwrap_or((0.0, 0.0)),
    })
}

/// Assets que viajan con el programa.
pub fn builtin_assets() -> Vec<AnimAsset> {
    [
        include_str!("../assets/anim/spinner.json"),
        include_str!("../assets/anim/rain.json"),
        include_str!("../assets/anim/sparks.json"),
        include_str!("../assets/anim/fire.json"),
        include_str!("../assets/anim/waves.json"),
        include_str!("../assets/anim/border.json"),
        include_str!("../assets/anim/star.json"),
        include_str!("../assets/anim/cursor.json"),
    ]
    .iter()
    .filter_map(|raw| parse_asset(raw))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_cycles_line_glyphs() {
        assert_eq!(rotate_glyph('/', 1), '-');
        assert_eq!(rotate_glyph('/', 2), '\\');
        assert_eq!(rotate_glyph('|', 4), '|');
        assert_eq!(rotate_glyph('x', 3), 'x');
    }

    #[test]
    fn keyframes_interpolate_position() {
        let art = vec![vec![Cell::glyph('#', [255, 255, 255])]];
        let mut object = AnimObject::new(1, "p", art);
        object.set_key(Key::new(0, 0, 0));
        object.set_key(Key::new(10, 20, 10));
        let mid = object.sample(5);
        assert_eq!((mid.x, mid.y), (10, 5));
    }

    #[test]
    fn compose_respects_bounds() {
        let art = vec![vec![Cell::glyph('#', [255, 255, 255])]];
        let mut doc = AnimDoc::new(8, 8);
        let mut object = AnimObject::new(1, "p", art);
        object.set_key(Key::new(0, 7, 7));
        doc.add_object(object);
        let frame = doc.compose(0);
        assert_eq!(frame[7 * 8 + 7].ch, '#');
    }
}
