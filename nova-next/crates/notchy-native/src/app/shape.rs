// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What it is now, closed to open, and how big.
use super::*;

impl App {
    /// How big the open island is beside the closed one's scale. All of it goes by this: its three
    /// pieces, their places, the mouse and the glass.
    pub(super) fn open_zoom(&self) -> f32 {
        let sizes = sizes(self.home.is_some());
        if self.bar_on() { sizes.1 / sizes.0 } else if self.tall_on() { tall::zoom(self.home.is_some()) } else { rest(sizes) }
    }
    /// How much bigger the island is now for the mouse on it.
    pub(super) fn swollen(&self, now: Instant) -> f32 {
        let rest = self.open_zoom();
        1.0 + (grown(rest) / rest - 1.0) * self.m.grow.get(now)
    }
    /// Device pixels in one px of what the island shows now.
    pub(super) fn unit(&self, now: Instant) -> f32 {
        self.place.k * if self.mode == Mode::Open { self.open_zoom() * self.swollen(now) } else { 1.0 }
    }
    /// For what is made once and shown at the closed island's scale.
    pub(super) fn kit_at_rest(&self) -> &Kit {
        self.kit.at(self.place.k);
        &self.kit
    }

    pub(super) fn island(&self, now: Instant) -> Rect {
        let by = self.swollen(now) * self.place.k / self.unit(now);
        let w = self.m.w.get(now) * by;
        Rect::new(WIN_W / 2.0 - w / 2.0, 0.0, w, self.m.h.get(now) * by)
    }

    pub(super) fn is_line(&self) -> bool {
        self.line && self.mode < Mode::Toast
    }

    /// The user's pin holds it open: not over a game or a film, under Settings, or while it is dragged.
    /// It opens again after these.
    pub(super) fn kept_open(&self) -> bool {
        self.facts.kept && !self.screened && !self.aside && !self.press.is_some_and(|p| p.1)
    }

    /// Ctrl+Alt+I: open, and it stays so; or closed.
    pub(super) fn keep_open(&mut self) {
        if self.covered {
            return;
        }
        let on = !(self.kept_open() || self.pinned);
        if self.screened {
            // over a full screen only for now: it is not to come back over the next game
            self.pinned = on;
        } else {
            (self.facts.kept, self.pinned) = (on, false);
        }
        self.hover &= on;
        self.dirty = true;
    }

    pub(super) fn set_mode(&mut self, now: Instant) {
        // (a notification waits a moment for its glass)
        let ready = !self.facts.toast.clear() || self.m.tint.to > 0.0 || self.solid() || !self.glass_asked;
        let (kept, toast) = (self.kept_open(), self.toast_until.is_some() && ready);
        // it closes only for what must not be missed, for that moment, and not over a note being written
        let t = &self.facts.toast;
        let news = t.matters() || t.note == Note::Done || (t.stays && !matches!(t.note, Note::Link | Note::Math));
        let held = self.pinned || (kept && (self.facts.lists.typing || (toast && !news)));
        let goal = kept && !held && !self.hover && self.peek_until.is_some() && self.goal_shown() && self.facts.tab != MATCHES;
        // renderer.js currentMode: an alert and a card stay under the cursor, to be clicked and read
        let timing = self.timer.active();
        let song = self.song.has && self.song.playing && !self.song.front && self.features.bool("mediaPill");
        // while it only works, the song keeps the notch
        let ai = self.ai_view.filter(|v| !song || v.state != ai::State::Working);
        (self.m.low, self.m.three, self.m.zoom) = (self.home.is_some() && self.place.pose == Pose::Low, self.three, self.open_zoom());
        let (size, z) = (self.open_size(), self.open_zoom());
        self.m.bar = self.small().then_some((size.0 * z, size.1 * z, size.2 * z));
        self.m.high = size.1;
        let next = if !held && toast && (self.facts.toast.stays || self.card.is_some() || (kept && !self.hover)) {
            Mode::Toast
        } else if !held && self.card.is_some() {
            Mode::Card
        } else if self.hover || self.pinned || (kept && !goal) || self.month.is_some() {
            Mode::Open
        } else if toast {
            Mode::Toast
        } else if self.peek_until.is_some() && (self.goal_shown() || !self.song.front) && (self.solid() || !self.glass_asked || matches!(self.mode, Mode::Peek | Mode::Open)) {
            Mode::Peek
        } else if self.facts.rec.is_some() || timing || self.facts.matches.as_ref().is_some_and(|m| m.live()) || song || ai.is_some() {
            Mode::Compact
        } else {
            Mode::Idle
        };
        if next != Mode::Open {
            self.glass_wait = None;
        }
        let next = if next == Mode::Open && self.mode <= Mode::Compact && self.glass_late(now) { self.mode } else { next };
        let now = if next > Mode::Compact && self.mode <= Mode::Compact {
            if next == Mode::Open {
                self.hatch();
            }
            // (under a full-screen game none of it is seen)
            if self.shown {
                self.glide_ready(now, next);
            }
            // what that took is not taken from the move
            Instant::now()
        } else { now };
        if next != self.mode {
            self.shrinking = (next as u8) < self.mode as u8;
            self.closing = self.mode == Mode::Open;
            if next == Mode::Peek && self.goal_shown() {
                self.party = Some(now);
            } else if next == Mode::Toast && self.facts.toast.clear() {
                // its glass is here: from now on it is on its way
                self.party = Some(now);
            } else if next != Mode::Toast {
                self.party = None;
            }
            self.leave_alerts();
            self.mode = next;
            self.dirty = true;
            self.show_times();
            // the list closes with the island; the devices are looked at as it opens
            self.facts.sound.menu = None;
            if next != Mode::Open {
                self.noting = false;
                self.facts.lists.missed_open = false;
                self.facts.timer.form.open = false;
                self.month = None;
                self.type_here(now, false);
            }
            if next == Mode::Open {
                self.sound_at = now - LOOK_EVERY;
            }
        }
        // ("No wave" in Settings is for the looks that ask how a song shows)
        let wave = timing && song && (self.m.side || !self.facts.face.has_room() || self.facts.played != Played::Cover);
        if next == Mode::Compact && (self.facts.timer.notch, self.facts.timer.wave) != (timing, wave) {
            (self.facts.timer.notch, self.facts.timer.wave, self.dirty) = (timing, wave, true);
        }
        if next == Mode::Compact {
            self.dirty |= ai.map(|v| v.state) != self.facts.ai.map(|v| v.state);
            self.facts.ai = ai;
            if std::mem::take(&mut self.ai_rings) && self.facts.ai_shown().is_some() {
                self.party = Some(now);
            }
        }
        if next > Mode::Compact && next != Mode::Open {
            self.alert = Some(self.big_of(next));
        }
        let own = self.own_size(next);
        self.m.shape(now, next, self.shrinking, self.is_line(), self.song.has || (next == Mode::Peek && self.goal_shown()), own, (self.facts.toast.note == Note::Prayer || self.facts.toast.lost(), self.facts.toast.clear()), (self.facts.marks(), self.facts.sys.used.iter().any(|u| !u.is_empty())));
        // the dot comes once the notch has closed, so it is seen to come
        let dot = self.news && next < Mode::Toast;
        self.m.news.go(now, dot as u8 as f32, if dot { 0.4 } else { 0.16 }, if dot { 0.25 } else { 0.0 }, if dot { SPRING } else { OUT });
    }

    /// The alert's or the card's.
    pub(super) fn own_size(&self, mode: Mode) -> (f32, f32, f32) {
        if mode == Mode::Card { (card::WIDTH, self.card_h, CARD_R) } else if self.m.side && !matches!(self.facts.toast.note, Note::Phone | Note::Update | Note::Lineup) { SIDE_TOAST } else { self.facts.toast.room() }
    }
}
