//! Métodos de `Editor` para el timeline de vídeo: clips, keyframes de
//! transformación, máscara, fondo, efectos, pistas y reproducción.

use crate::editor::{Editor, TimelineUiDragKind};
use crate::model::{Cell, Rgb};
use crate::scene::Transform;
impl Editor {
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
}
