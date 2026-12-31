// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The island is dragged anywhere: let go, it goes to the nearest edge of that display and stays there.
//! Where it belongs and where it waits over a browser are two places, each kept on its own.
use super::*;

/// How close to a side it stands up while it is dragged, and to the middle or the end of an edge it is pulled there.
const STANDS: f32 = 56.0;
const PULLS: f32 = 48.0;
const SNAP_FOR: f32 = 0.36;
const BROWSER: &str = "place-browser.json";

/// The edge nearest to a point of a display `w` wide with `work` free on it: the pose, and how far
/// from the middle and from the top the island is there.
fn nearest(x: f32, y: f32, w: f32, work: (f32, f32)) -> (Pose, f32, f32) {
    let edges = [(y - work.0, Pose::Top), (work.1 - y, Pose::Low), (x, Pose::Left), (w - x, Pose::Right)];
    let pose = edges.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
    let (mid, half) = (x - w / 2.0, (work.0 + work.1) / 2.0);
    // (Place keeps it inside the display)
    let mid = if mid.abs() < PULLS { 0.0 } else if mid.abs() > w / 2.0 - HALF.0 - PULLS { mid.signum() * w } else { mid };
    match pose {
        Pose::Top => (pose, mid, 0.0),
        Pose::Low => (pose, mid, work.1),
        _ => (pose, 0.0, if (y - half).abs() < PULLS { half } else { y }),
    }
}
/// The closed island's middle there, in device pixels.
fn middle(p: &Place) -> (f32, f32) {
    let x = match p.pose {
        Pose::Left => 20.0,
        Pose::Right => p.width as f32 / p.k - 20.0,
        _ => p.width as f32 / p.k / 2.0 + p.mid,
    };
    (p.left as f32 + x * p.k, p.top as f32 + (p.down + if p.pose.side() { 0.0 } else { 16.0 }) * p.k)
}

/// The rest of its way to the edge.
pub(super) struct Slip {
    from: (f32, f32),
    left: Anim,
}

impl App {
    /// The cursor moved with the island pressed; true once it is a drag.
    pub(super) fn drag(&mut self) -> Result<bool> {
        let Some((from, dragging)) = self.press else { return Ok(false) };
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let p = self.mouse.unwrap_or(p);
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
            self.slip = None;
            // (the handle beside a browser becomes the island it is)
            (self.hover, self.pinned, self.out_at, self.line, self.dirty) = (false, false, None, false, true);
        }
        let docked = self.home.is_some();
        let on = Place::sized_at(p, 0.0, 0.0, Pose::Top, docked);
        let (x, y, w) = ((p.x - on.left) as f32 / on.k, (p.y - on.top) as f32 / on.k, on.width as f32 / on.k);
        let pose = if x < STANDS { Pose::Left } else if x > w - STANDS { Pose::Right } else { Pose::Low };
        if pose.side() != self.place.pose.side() {
            self.grab = (0.0, if pose.side() { 0.0 } else { 16.0 });
        }
        self.go_to(Place::sized_at(p, x - w / 2.0 - self.grab.0, y - self.grab.1, pose, docked));
        Ok(true)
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
            self.snap(now);
            // it doesn't open under the cursor that brought it, until that leaves
            self.set_active(now, false);
            (self.hover, self.out_at, self.inside, self.leave) = (false, None, None, true);
        }
        dragged
    }

    /// To the nearest edge from where it is now, and kept there.
    fn snap(&mut self, now: Instant) {
        let (p, docked, from) = (self.place, self.home.is_some(), middle(&self.place));
        let at = POINT { x: from.0 as i32, y: from.1 as i32 };
        let (pose, mid, down) = nearest((from.0 - p.left as f32) / p.k, (from.1 - p.top as f32) / p.k, p.width as f32 / p.k, p.work);
        let to = Place::sized_at(at, mid, down, pose, docked);
        let end = middle(&to);
        let mut left = Anim::new(1.0);
        left.go(now, 0.0, SNAP_FOR, 0.0, GLIDE);
        self.slip = Some(Slip { from: (from.0 - end.0, from.1 - end.1), left });
        // beside a browser it waits as a handle
        (self.line, self.dirty) = (docked && pose.side(), true);
        self.go_to(to);
        if docked { self.keep_browser_place() } else { self.keep_place() }
    }
    /// One step of its way there; true while there is more.
    pub(super) fn slip_on(&mut self, now: Instant) -> bool {
        let Some(s) = &self.slip else { return false };
        if !s.left.moving(now) {
            self.slip = None;
        }
        self.come();
        self.slip.is_some()
    }
    /// How far from its place the window still is, in device pixels.
    pub(super) fn slipped(&self) -> (i32, i32) {
        self.slip.as_ref().map_or((0, 0), |s| { let k = s.left.get(Instant::now()); ((s.from.0 * k).round() as i32, (s.from.1 * k).round() as i32) })
    }

    /// Where it was put over a browser: on which display, and in device pixels, as its size may change.
    fn keep_browser_place(&self) {
        let p = &self.place;
        let _ = Store::new(self.dir.clone()).save(BROWSER, &json!({ "x": p.left + p.width / 2, "y": p.top, "mid": p.mid * p.k, "down": p.down * p.k, "pose": match p.pose { Pose::Left => "left", Pose::Right => "right", Pose::Top => "top", Pose::Low => "low" } }));
    }
    pub(super) fn browser_place(&self) -> Option<Place> {
        let v = Store::new(self.dir.clone()).load(BROWSER)?;
        let n = |k: &str| v[k].as_f64().map(|n| n as f32);
        let p = POINT { x: n("x")? as i32, y: n("y")? as i32 };
        let on = Place::sized_at(p, 0.0, 0.0, Pose::Top, true);
        let (mid, down) = (n("mid")? / on.k, n("down")? / on.k);
        let (pose, down) = match v["pose"].as_str()? {
            "left" => (Pose::Left, down),
            "right" => (Pose::Right, down),
            "top" => (Pose::Low, 0.0),
            _ => (Pose::Low, on.work.1),
        };
        Some(Place::sized_at(p, mid, down, pose, true))
    }
    pub(super) fn forget_browser_place(&self) {
        let _ = std::fs::remove_file(self.dir.join(BROWSER));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_to_the_nearest_edge() {
        // 1920 x 1080 at 125 %, with a taskbar
        let (w, work) = (1280.0, (0.0, 688.0));
        let at = |x: f32, y: f32| nearest(x, y, w, work);
        assert_eq!(at(900.0, 60.0), (Pose::Top, 260.0, 0.0));
        assert_eq!(at(660.0, 60.0), (Pose::Top, 0.0, 0.0), "the middle pulls it");
        assert_eq!(at(400.0, 600.0), (Pose::Low, -240.0, 688.0));
        assert_eq!(at(60.0, 200.0), (Pose::Left, 0.0, 200.0));
        assert_eq!(at(1200.0, 330.0), (Pose::Right, 0.0, 344.0));
        // a corner: all the way to the end of its edge
        assert!(at(1150.0, 20.0).1 >= w / 2.0 && at(150.0, 680.0).1 <= -w / 2.0);
    }
}