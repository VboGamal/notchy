//! Where the island is: dragged, home, out of a browser's way, on another display.
use super::*;

impl App {
    /// Its place now: as the thin line over a browser's tabs it is on the screen's top edge.
    pub(super) fn spot(&self) -> Place {
        if self.line && !self.place.pose.side() { Place { down: 0.0, pose: Pose::Top, ..self.place } } else { self.place }
    }

    /// The thin line over a browser's tabs.
    pub(super) fn update_line(&mut self, now: Instant) {
        // it is where it belongs that counts, not where it went
        let p = self.home.unwrap_or(self.place);
        if self.held() || p.pose.side() {
            return;
        }
        let k = p.k;
        let (w, h, _) = if self.mode == Mode::Compact { COMPACT } else { IDLE };
        let (x, y) = (p.x() as f32 + (p.anchor().0 - w / 2.0) * k, p.top as f32 + p.down * k);
        let want = self.facts.rec.is_none() && self.features.bool("browserLine") && self.browser.is_some_and(|b| x < b.right as f32 && x + w * k > b.left as f32 && y < b.top as f32 + TAB_BAND * k && y + h * k > b.top as f32);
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
            Some("line") => None,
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

    /// The cursor moved with the island pressed; true once it is a drag.
    pub(super) fn drag(&mut self) -> Result<bool> {
        // (out of a browser's way it stays where it is)
        let Some((from, dragging)) = self.press.filter(|_| self.home.is_none()) else { return Ok(false) };
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let (dx, dy) = ((p.x - from.x) as f32 / self.place.k, (p.y - from.y) as f32 / self.place.k);
        if !dragging {
            if dx.hypot(dy) < 5.0 {
                return Ok(false);
            }
            // sideways is another song, down takes it off the edge
            if self.swipe.is_some() || (self.can_swipe() && dx.abs() > dy.abs()) {
                self.swipe = Some(dx);
                self.m.pull = Anim::new(12.0 * (dx / 60.0).tanh());
                self.dirty = true;
                return Ok(true);
            }
            // held near where it was pressed, on the closed island it becomes
            let (p, a) = (self.place, self.place.anchor());
            let (x, y) = ((from.x - p.x()) as f32 / p.k - a.0, (from.y - p.y()) as f32 / p.k - a.1);
            self.grab = (x.clamp(16.0 - IDLE.0 / 2.0, IDLE.0 / 2.0 - 16.0), if p.pose.side() { y.clamp(20.0 - HALF.1, HALF.1 - 20.0) } else { y.clamp(4.0, 28.0) });
            self.press = Some((from, true));
            (self.hover, self.pinned, self.out_at) = (false, false, None);
        }
        let on = Place::at(p, 0.0, 0.0, Pose::Top);
        let (x, y) = ((p.x - on.left) as f32 / on.k - on.width as f32 / on.k / 2.0, (p.y - on.top) as f32 / on.k);
        // on a side it slides along it; past the screen's middle it goes to the other
        let pose = if !self.place.pose.side() { Pose::Low } else if x < 0.0 { Pose::Left } else { Pose::Right };
        self.go_to(Place::at(p, x - self.grab.0, y - self.grab.1, pose));
        Ok(true)
    }

    /// The window to the island's place.
    pub(super) fn come(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, self.spot().x(), self.spot().y(), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// Let go of; true when it was dragged.
    pub(super) fn drop(&mut self, now: Instant) -> bool {
        let Some((_, dragged)) = self.press.take() else { return false };
        unsafe {
            let _ = ReleaseCapture();
        }
        if let Some(dx) = self.swipe.take() {
            self.m.pull.go(now, 0.0, 0.35, 0.0, SPRING);
            self.dirty = true;
            if dx.abs() >= SWIPE {
                self.skip(now, dx < 0.0);
            }
            return true;
        }
        if dragged {
            self.keep_place();
            // it doesn't open under the cursor that brought it, until that leaves
            self.set_active(now, false);
            (self.hover, self.out_at, self.inside, self.leave) = (false, None, None, true);
        }
        dragged
    }

    pub(super) fn go_home(&mut self) {
        // (beside a browser it was a handle, not the line)
        self.line &= self.home.take().is_none();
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
        if was.k != to.k {
            // to or from a browser on the same display only the size is another: the song stays
            // shortcut: its cover keeps the pixels it had until the next song
            let size = to.size();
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
