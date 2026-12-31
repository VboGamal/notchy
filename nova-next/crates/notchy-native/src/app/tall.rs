// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The upright panel the island opens as on a side of the screen: when, how big, and the mouse on it.
use super::*;
use crate::scene::tall::{self, View};

/// Its scale beside the closed notch's.
pub(super) fn zoom(docked: bool) -> f32 {
    let (closed, open) = sizes(docked);
    if docked { open / closed / SCALE } else { rest((closed, open)) }
}
/// The window's size for it, with room for its shadow.
pub(super) fn window(docked: bool) -> (f32, f32) {
    (0.0, tall::SIZE.1 * zoom(docked) + 40.0)
}

impl App {
    /// (the classic card stays the card it was)
    pub(super) fn tall_on(&self) -> bool {
        self.three && self.place.pose.side()
    }
    /// It opens as something else than the wide island.
    pub(super) fn small(&self) -> bool {
        self.bar_on() || self.tall_on()
    }
    /// The open island's size at its own scale.
    pub(super) fn open_size(&self) -> (f32, f32, f32) {
        if self.bar_on() { crate::scene::bar::size(&self.facts) } else if self.tall_on() { tall::SIZE } else { open_size(&self.facts) }
    }
    pub(super) fn tall_step(&mut self) {
        let v = self.tall_on().then(|| View { right: self.place.pose == Pose::Right });
        self.dirty |= v != self.facts.tall;
        self.facts.tall = v;
    }

    /// The wheel over it: its lists, the brightness, and the volume everywhere else. False: it isn't open.
    pub(super) fn tall_wheel(&mut self, now: Instant, delta: i32) -> bool {
        if self.facts.tall.is_none() || !self.active || self.mode != Mode::Open {
            return false;
        }
        let at = self.cursor();
        if self.hit(at.0, at.1) == Some(Target::Bright) {
            self.turn(now, Target::Bright, delta);
            return true;
        }
        let ((x, y), down) = (tall::over(&self.facts, at.0, at.1), delta <= 0);
        let step = |at: usize, by: usize, most: usize| if down { (at + by).min(most) } else { at.min(most).saturating_sub(by) };
        let (f, inside) = (&mut self.facts, x >= 0.0 && y >= 48.0);
        self.dirty = true;
        match f.tab {
            2 if inside && y >= 290.0 && f.timer.chips.len() > 3 => f.timer.scroll = step(f.timer.scroll, 1, f.timer.chips.len() - 3),
            3 if tall::sounds_over(&f.sound, x, y) > 0.0 => f.sound.scroll = (f.sound.scroll - delta as f32 / 1.2).clamp(0.0, tall::sounds_over(&f.sound, x, y)),
            5 | 6 if inside => {
                let (v, clips) = (&mut f.lists, f.tab == 6);
                let (len, seen) = (if clips { v.clips.len() } else { v.notes.len() }, tall::rows(clips, v));
                if let Some(full) = v.full.as_mut().filter(|_| clips) {
                    full.scroll = (full.scroll - delta as f32 / 1.2).clamp(0.0, tall::text_over(&self.kit, &full.text));
                } else if clips && v.missed_open && !v.missed.is_empty() {
                    v.missed_at = step(v.missed_at, 2, v.missed.len().saturating_sub(6));
                } else {
                    v.scroll[clips as usize] = step(v.scroll[clips as usize], 2, len.saturating_sub(seen));
                }
            }
            ALERTS if inside => {
                if let Some(v) = &mut f.inbox {
                    v.scroll(down);
                }
            }
            MATCHES if inside => {
                let Some(v) = &mut f.matches else { return true };
                if let Some(g) = &v.game {
                    if !g.lineups {
                        self.matches.scroll_game(g, down);
                    }
                    self.show_matches();
                } else if let Some(t) = &v.table {
                    self.matches.scroll(t, down);
                    self.show_matches();
                } else {
                    v.at = step(v.at, 1, v.shown(true).len().saturating_sub(tall::GAMES));
                }
            }
            tab => {
                if self.turn(now, Target::Volume, delta) && tab != 3 {
                    self.vol_shown = Some(now + Duration::from_millis(1600));
                }
            }
        }
        true
    }
}