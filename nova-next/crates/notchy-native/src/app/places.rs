// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Where the island is: home, out of a browser's way, on another display.
use super::*;

impl App {
    /// Its place now: as the thin line over a browser's tabs it is on the screen's top edge.
    pub(super) fn spot(&self) -> Place {
        if self.line && !self.place.pose.side() { Place { down: 0.0, pose: Pose::Top, ..self.place } } else { self.place }
    }

    /// The thin line over a browser's tabs, or everywhere when Settings says so.
    pub(super) fn update_line(&mut self, now: Instant) {
        // it is where it belongs that counts, not where it went
        let p = self.home.unwrap_or(self.place);
        if self.held() || p.pose.side() {
            return;
        }
        let k = p.k;
        let (w, h, _) = if self.mode == Mode::Compact { COMPACT } else { IDLE };
        let (x, y) = (p.x() as f32 + (p.anchor().0 - w / 2.0) * k, p.top as f32 + p.down * k);
        let over = |b: RECT| x < b.right as f32 && x + w * k > b.left as f32 && y < b.top as f32 + TAB_BAND * k && y + h * k > b.top as f32;
        let want = self.facts.rec.is_none() && (self.features.bool("lineAlways") || self.features.bool("browserLine") && self.browser.is_some_and(over));
        let there = self.hop.map_or(self.line || self.home.is_some(), |h| h.away);
        if !self.steady.due(now, want, there) || self.hop.is_some() {
            return;
        }
        // not seen, or the notch on the edge only gets thin: nothing goes anywhere
        if !self.shown || self.covered || (p.pose == Pose::Top && self.over_browser(p).is_none() && self.home.is_none()) {
            return self.change_places(want);
        }
        self.glide_make();
        self.hop = Some(Hop { away: want, gone: false, there: false });
        self.near.go(now, 0.0, OUT_FOR, 0.0, LEAVE);
    }

    /// It is used, or says something: it stays where it is.
    pub(super) fn held(&self) -> bool {
        self.active || self.mode >= Mode::Toast || self.press.is_some()
    }

    /// Where it goes from there while a browser is under it; none when it only becomes the thin line.
    pub(super) fn over_browser(&self, p: Place) -> Option<Place> {
        let at = POINT { x: p.left + p.width / 2, y: p.top };
        match self.features.get()["browserSpot"].as_str() {
            _ if self.features.bool("lineAlways") => None,
            Some("line") => None,
            // it was put somewhere there
            _ if let Some(put) = self.browser_place() => Some(put),
            Some("side") => Some(Place::docked(at, Pose::Left)),
            _ => Some(Place::docked(at, Pose::Low)),
        }
    }

    pub(super) fn change_places(&mut self, away: bool) {
        self.dirty = true;
        let p = self.home.unwrap_or(self.place);
        match self.over_browser(p) {
            Some(to) if away => {
                self.home = Some(p);
                self.line = to.pose.side();
                self.go_to(to);
                if self.line {
                    // it comes as the handle it is, not as a notch that shrinks to one
                    (self.m.w, self.m.h, self.m.r) = (Anim::new(EDGE.0), Anim::new(EDGE.1), Anim::new(EDGE.2));
                }
            }
            _ => {
                self.line = away;
                if let Some(home) = self.home.take() {
                    self.go_to(home);
                }
                self.come();
            }
        }
    }

    /// One picture of its way to the browser's place or back; true while there is more.
    pub(super) fn hop_on(&mut self, now: Instant) -> bool {
        let Some(h) = self.hop else {
            self.shift = hop_look(self.spot().pose, self.near.get(now));
            return self.near.moving(now);
        };
        if !h.there && self.held() {
            // opened, or something to say, before it was away: back where it was
            self.hop = None;
            self.steady = Steady::default();
            self.near.go(now, 1.0, OUT_FOR, 0.0, GLIDE);
        } else if h.there {
            if !self.near.moving(now) {
                self.hop = None;
            }
        } else if h.gone {
            self.change_places(h.away);
            self.hop = Some(Hop { there: true, ..h });
            self.near = Anim::new(0.0);
            self.near.go(now, 1.0, IN_FOR, 0.0, GLIDE);
        } else if !self.near.moving(now) {
            self.hop = Some(Hop { gone: true, ..h });
        }
        self.shift = hop_look(self.spot().pose, self.near.get(now));
        true
    }

    /// No longer on its way: it is where it is.
    pub(super) fn land(&mut self) {
        (self.hop, self.near, self.steady) = (None, Anim::new(1.0), Steady::default());
    }

    /// Settings has another size: everywhere it is, or belongs, at once.
    /// shortcut: a song's cover keeps the pixels it had until the next song
    pub(super) fn resize(&mut self) {
        self.land();
        match self.home.map(|h| h.sized()) {
            Some(home) => (self.home, self.place) = (Some(home), self.over_browser(home).unwrap_or(home)),
            None => self.place = self.place.sized(),
        }
        self.keep_place();
        self.scene.forget_names();
        // (settle makes the window's picture again; a card needs its words made too)
        if self.card.is_some() {
            let _ = self.rescale();
        }
        self.come();
    }

    /// Everything again at the display's scale.
    pub(super) fn rescale(&mut self) -> Result<()> {
        self.glide = None;
        self.kit = Kit::new(self.place.k)?;
        self.s = Surface::new(&self.kit, self.place.size().0, self.place.size().1, self.place.k)?;
        let (card, glass, art) = (self.scene.take_card(), self.scene.take_glass(), self.scene.take_art());
        self.scene = Scene::new();
        self.scene.set_glass(glass);
        // the cover at the new scale comes with the song, asked for as new: until then the song is drawn with this one
        self.scene.set_art(art);
        self.song = Song::default();
        (self.dirty, self.shown) = (true, false);
        // a card that is there stays, its words made for the new scale
        if let Some(c) = card {
            self.lay_card(c.item)?;
        }
        Ok(())
    }

    /// The window to the island's place.
    pub(super) fn come(&self) {
        let ((x, y), p) = (self.slipped(), self.spot());
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, p.x() + x, p.y() + y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub(super) fn go_home(&mut self) {
        // (beside a browser it was a handle, not the line)
        self.line &= self.home.take().is_none();
        self.forget_browser_place();
        self.land();
        self.go_to(Place::at(POINT::default(), 0.0, 0.0, Pose::Top));
        self.keep_place();
    }

    /// On the nearest side of its display, or off it again (core.rs set_vertical).
    pub(super) fn stand(&mut self, on: bool) {
        self.line &= self.home.is_none();
        let p = self.home.take().unwrap_or(self.place);
        self.land();
        if on == p.pose.side() {
            self.go_to(p);
            return;
        }
        let half = p.width as f32 / p.k / 2.0;
        let (mid, down, pose) = match p.pose {
            Pose::Left => (260.0 - half, p.down - HALF.1, Pose::Low),
            Pose::Right => (half - 260.0, p.down - HALF.1, Pose::Low),
            _ => (p.mid, p.down + HALF.1, if p.mid < 0.0 { Pose::Left } else { Pose::Right }),
        };
        self.go_to(Place::at(POINT { x: p.left + p.width / 2, y: p.top }, mid, down, pose));
        self.keep_place();
    }

    pub(super) fn go_to(&mut self, to: Place) {
        let was = std::mem::replace(&mut self.place, to);
        let size = to.size();
        // (the same scale can still need another window: a bigger open island there, or a side's height)
        if was.k != to.k || was.size() != size {
            // to or from a browser on the same display only the size is another: the song stays
            // shortcut: its cover keeps the pixels it had until the next song
            let made = if was.left == to.left && was.width == to.width && self.card.is_none() { Kit::new(to.k).and_then(|kit| Surface::new(&kit, size.0, size.1, to.k).map(|s| (kit, s))).ok() } else { None };
            match made {
                Some((kit, s)) => {
                    (self.kit, self.s, self.dirty, self.shown) = (kit, s, true, false);
                    (self.wings, self.glide, self.under) = (None, None, None);
                    self.scene.renew();
                }
                None => {
                    let _ = self.rescale();
                }
            }
        }
        if was.pose != to.pose {
            // another shape: at once, as the window jumps with it
            self.reshape();
            self.dirty = true;
        }
        self.come();
    }
    /// On a side it has another shape, and starts closed.
    pub(super) fn reshape(&mut self) {
        let side = self.place.pose.side();
        if self.m.side != side {
            self.m = Moves { side, ..Moves::new() };
            (self.mode, self.active, self.hover, self.pinned) = (Mode::Idle, false, false, false);
            self.show_side();
        }
    }

    pub(super) fn keep_place(&self) {
        let p = &self.home.unwrap_or(self.place);
        let _ = Store::new(self.dir.clone()).save("place.json", &json!({ "x": p.left + p.width / 2, "y": p.top, "mid": p.mid, "down": p.down, "side": match p.pose { Pose::Left => Some("left"), Pose::Right => Some("right"), _ => None } }));
    }
}
