// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The bar the island opens as at the screen's bottom, over a browser: which tool is open above it.
use super::*;
use crate::scene::bar::{self, View, GAP, LIFT, SOUND};

/// Quick, then soft, with no spring.
pub const GLIDE: [f32; 4] = [0.25, 1.0, 0.5, 1.0];
/// How much of the waiting capsule is seen, where the bar is see-through.
const FAINT: f32 = 0.38;

pub struct Bar {
    tool: Option<usize>,
    /// the tool in the card, also while it goes
    shown: Option<usize>,
    pop: Anim,
    faint: Anim,
    /// the whole window's, 0..255
    pub alpha: u8,
    open: bool,
    /// the tab the island had where it belongs
    tab: usize,
}
impl Bar {
    pub fn new() -> Bar {
        Bar { tool: None, shown: None, pop: Anim::new(0.0), faint: Anim::new(1.0), alpha: 255, open: false, tab: 0 }
    }
    pub fn with_tool(&self) -> bool {
        self.shown.is_some()
    }
    /// How much of it is seen then, 0..1.
    pub fn seen(&self, t: Instant) -> f32 {
        self.faint.get(t).clamp(0.0, 1.0)
    }
}

impl App {
    /// Out of a browser's way at the bottom: it opens as the bar.
    pub fn bar_on(&self) -> bool {
        self.home.is_some() && self.place.pose == Pose::Low
    }

    /// What the bar shows now; true while it moves.
    pub fn bar_step(&mut self, now: Instant) -> bool {
        if !self.bar_on() {
            if self.facts.bar.take().is_some() {
                let tab = std::mem::replace(&mut self.bar, Bar::new()).tab;
                self.select(now, tab);
                self.dirty = true;
            }
            return false;
        }
        if self.facts.bar.is_none() {
            self.bar.tab = self.facts.tab;
        }
        let (open, clear) = (self.mode == Mode::Open, self.features.bool("barClear"));
        if std::mem::replace(&mut self.bar.open, open) != open {
            if open {
                self.show_side();
            } else {
                self.tool(now, None);
            }
        }
        let b = &mut self.bar;
        let waits = clear && self.mode <= Mode::Compact && self.inside.is_none();
        b.faint.go(now, if waits { FAINT } else { 1.0 }, if waits { 0.3 } else { 0.16 }, 0.0, OUT);
        b.alpha = (b.faint.get(now).clamp(0.0, 1.0) * 255.0).round() as u8;
        let moving = b.pop.moving(now) || b.faint.moving(now);
        if b.tool.is_none() && !b.pop.moving(now) {
            b.shown = None;
            // nothing of a tab is seen: none is kept up to date
            self.facts.tab = 0;
        }
        let v = Some(View { tool: b.shown, pop: b.pop.get(now), clear });
        self.dirty |= v != self.facts.bar;
        self.facts.bar = v;
        moving
    }

    /// Opens a tool above the bar, or closes it. Gives back the tab whose facts it needs.
    pub fn tool(&mut self, now: Instant, tool: Option<usize>) -> Option<usize> {
        let b = &mut self.bar;
        if tool != b.tool {
            b.tool = tool;
            if tool.is_some() {
                if tool != b.shown {
                    b.pop = Anim::new(if b.shown.is_some() { 0.4 } else { 0.0 });
                }
                b.shown = tool;
            }
            b.pop.go(now, tool.is_some() as u8 as f32, if tool.is_some() { 0.32 } else { 0.2 }, 0.0, GLIDE);
            self.dirty = true;
        }
        if tool.is_none() {
            self.leave_alerts();
            self.type_here(now, false);
            self.month = None;
        }
        // its two bars need none of the Sound tab's devices
        tool.map(|t| if t == SOUND { 0 } else { t })
    }
    /// A press on a tool's icon.
    pub fn press_tool(&mut self, now: Instant, i: usize) {
        self.select(now, if self.bar.tool == Some(i) { 0 } else { i });
    }

    /// How far above the island's top the open tab's own coordinates start.
    pub fn card_up(&self) -> f32 {
        if self.facts.bar.is_some() { LIFT } else { 0.0 }
    }
    /// Where the mouse is on the open tab, wherever that is drawn.
    pub fn over_tab(&self) -> (f32, f32) {
        let (x, y) = self.cursor();
        (x, y + self.card_up())
    }
    /// The bar with its card, when the mouse is anywhere on them.
    pub fn with_card(&self, r: Rect) -> Rect {
        match self.bar.tool.filter(|_| self.active && self.mode == Mode::Open && self.facts.bar.is_some()) {
            Some(i) => {
                let c = bar::card(i, &self.facts);
                r.with(Rect { y: c.y - LIFT, h: c.h + GAP, ..c })
            }
            None => r,
        }
    }
    pub fn bar_hit(&self, x: f32, y: f32) -> Option<Target> {
        let up = y + LIFT;
        match self.bar.tool {
            _ if y >= 0.0 => bar::hit(&self.facts, x, y),
            Some(SOUND) => bar::levels(&self.facts).into_iter().find(|(_, b)| b.has(x, up)).map(|p| p.0),
            Some(i) if bar::card(i, &self.facts).has(x, up) => {
                let r = Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1);
                Places::new(&self.kit, r, &self.facts, &tab_looks(self.facts.tab)).hit(&self.kit, &self.facts, x, up)
            }
            _ => None,
        }
    }
    /// Where along a level of the Sound card the mouse is; None: it isn't open.
    pub fn bar_along(&self, t: Target, x: f32) -> Option<f32> {
        (self.facts.bar.is_some() && self.bar.tool == Some(SOUND)).then(|| bar::along(t, &self.facts, x))
    }

    /// Up and down with two fingers over the bar or the Sound card. False: it is the open tool's.
    pub fn bar_wheel(&mut self, now: Instant, delta: i32) -> bool {
        if self.facts.bar.is_none() || !self.active || self.mode != Mode::Open {
            return false;
        }
        let ((x, y), sound) = (self.cursor(), self.bar.tool == Some(SOUND));
        if y < 0.0 && !sound {
            return false;
        }
        let t = self.bar_hit(x, y).filter(|t| *t == Target::Bright).unwrap_or(Target::Volume);
        if self.turn(now, t, delta) && !sound {
            self.vol_shown = Some(now + Duration::from_millis(1600));
        }
        true
    }
}
