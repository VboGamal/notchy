//! The two pieces beside the open island: the day, the prayer and the match on its left, and the
//! tools with the brightness and the volume on its right. Each has a window of its own.
use super::*;

/// A piece, and its window: room around it for the shadow and for growing under the mouse.
pub const W: f32 = 300.0;
pub const H: f32 = OPEN.1;
/// the narrowest one, on a small display
pub const LEAST: f32 = 232.0;
pub const GAP: f32 = 14.0;
pub const WIN: (f32, f32) = (340.0, 300.0);
/// How far down its window a piece is that doesn't hang from the screen's edge.
pub const LOW: f32 = 16.0;
/// How much bigger a piece is under the mouse.
pub const GROWS: (f32, f32) = (8.0, 8.0);

/// What can light up: the tabs' tiles, then the two bars.
pub const PARTS: usize = TABS + 2;
pub fn part(t: Target) -> Option<usize> {
    match t {
        Target::Tab(i) => Some(i),
        Target::Bright => Some(TABS),
        Target::Volume => Some(TABS + 1),
        _ => None,
    }
}

/// The pieces' moving values, worked out.
#[derive(Clone, Copy, Default)]
pub struct Lit {
    pub grow: f32,
    pub hover: [f32; PARTS],
    pub press: [f32; PARTS],
}

const ICONS: [&[&str]; TABS] = [NOTE, MOON, CLOCK, SPEAKER, PULSE, PAGE, CLIP, BALL, BELL];
const LABEL: Font = font(12.5, 600);

/// Where the buttons of a piece `w` wide are, from its own corner.
pub fn places(left: bool, w: f32, f: &Facts) -> Vec<(Target, Rect)> {
    let (x, room) = (14.0, w - 28.0);
    if left {
        let Some(_) = &f.matches else { return vec![(Target::Tab(1), Rect::new(x, 76.0, room, 170.0))] };
        return vec![(Target::Tab(1), Rect::new(x, 76.0, room, 81.0)), (Target::Tab(MATCHES), Rect::new(x, 165.0, room, 81.0))];
    }
    let shown: Vec<usize> = ROW.into_iter().filter(|i| (f.matches.is_some() || *i != MATCHES) && (f.inbox.is_some() || *i != ALERTS)).collect();
    let rows = shown.len().div_ceil(3) as f32;
    let (tw, th) = ((room - 16.0) / 3.0, (174.0 - 8.0 * (rows - 1.0)) / rows);
    // the last row's share the whole of it
    let last = shown.len() - (shown.len() - 1) % 3 - 1;
    let short = (room - 8.0 * (shown.len() - last - 1) as f32) / (shown.len() - last) as f32;
    let mut v: Vec<_> = shown.into_iter().enumerate().map(|(n, i)| {
        let tw = if n < last { tw } else { short };
        (Target::Tab(i), Rect::new(x + (n % 3) as f32 * (tw + 8.0), 14.0 + (n / 3) as f32 * (th + 8.0), tw, th))
    }).collect();
    // a display whose light can't be set from here has the volume alone
    let bars: &[Target] = if f.sys.bright.is_some() { &[Target::Bright, Target::Volume] } else { &[Target::Volume] };
    v.extend(bars.iter().enumerate().map(|(n, t)| (*t, Rect::new(x, if bars.len() == 1 { 210.0 } else { 197.0 + 26.0 * n as f32 }, room, 24.0))));
    v
}
pub fn hit(left: bool, w: f32, f: &Facts, x: f32, y: f32) -> Option<Target> {
    places(left, w, f).into_iter().find(|(_, b)| b.has(x, y)).map(|(t, _)| t)
}
/// A bar's line in its box: from where, and how long.
fn line(b: Rect) -> (f32, f32) {
    (b.x + 30.0, b.w - 30.0 - 44.0)
}
/// How far along that bar the mouse is, 0..1.
pub fn along(t: Target, w: f32, f: &Facts, x: f32) -> f32 {
    let Some((_, b)) = places(false, w, f).into_iter().find(|p| p.0 == t) else { return 0.0 };
    let (from, len) = line(b);
    ((x - from) / len).clamp(0.0, 1.0)
}

/// A box in a piece: it grows a little under the mouse and gives under a press.
fn tile(kit: &Kit, s: &Surface, b: Rect, hover: f32, press: f32, on: bool) -> Result<Rect> {
    let b = b.inset(2.5 * press - 3.0 * hover);
    if on {
        s.fill(b, 16.0, MINT)?;
        return Ok(b);
    }
    s.fill(b, 16.0, white(0.075 + 0.085 * hover))?;
    s.ring(kit, b, 16.0, b.inset(0.7), 15.3, white(0.05 + 0.06 * hover))?;
    Ok(b)
}

impl Scene {
    /// One piece in its window. `self` has only its glass; the clubs' pictures are the island's.
    #[allow(clippy::too_many_arguments)]
    pub fn wing(&mut self, main: &Scene, kit: &Kit, s: &Surface, left: bool, w: f32, fr: &Frame, f: &Facts, lit: &Lit) -> Result<()> {
        let k = lit.grow;
        let top = if fr.pose == Pose::Top { 0.0 } else { LOW - GROWS.1 * k / 2.0 };
        s.at.set((0, (top * s.k).round() as i32));
        let fr = Frame { cx: WIN.0 / 2.0, w: w + GROWS.0 * k, h: H + GROWS.1 * k, r: OPEN.2, look: Look::Open, carded: 0.0, tint: 1.0, shadow: 1.0, party: None, ..fr.clone() };
        let r = fr.rect();
        let shape = fr.pose.body(r);
        s.begin();
        self.shadows(kit, s, r, shape, &fr)?;
        self.surface(kit, s, r, shape, &fr, (0.0, None))?;
        // what is in it stays where it was
        let o = (WIN.0 / 2.0 - w / 2.0, if fr.pose == Pose::Top { 0.0 } else { GROWS.1 * k / 2.0 });
        for (t, b) in places(left, w, f) {
            let n = part(t).unwrap_or(0);
            let (b, h, p) = (Rect { x: b.x + o.0, y: b.y + o.1, ..b }, lit.hover[n], lit.press[n]);
            match t {
                Target::Tab(1) if left => self.next_prayer(kit, s, b, f, h, p)?,
                Target::Tab(MATCHES) if left => main.big_match(kit, s, b, f, h, p)?,
                Target::Tab(i) => {
                    let on = i == f.tab;
                    let b = tile(kit, s, b, h, p, on)?;
                    let c = if on { PLAY_INK } else { WHITE };
                    let (cx, cy) = b.center();
                    let (size, line) = (20.0 + 2.0 * h, kit.line(LABEL));
                    let y = cy - (20.0 + 3.0 + line) / 2.0;
                    s.icon(kit, ICONS[i], Rect::new(cx - size / 2.0, y + 10.0 - size / 2.0, size, size), S, c)?;
                    let name = kit.measure(TAB_NAMES[i], LABEL);
                    s.text(kit, TAB_NAMES[i], LABEL, cx - name / 2.0, y + 23.0, 0.0, 1000.0, false, if on { c } else { SOFT.mix(WHITE, h) })?;
                }
                t => {
                    let (v, icon) = if t == Target::Bright { (f.sys.bright.unwrap_or(0) as f32 / 100.0, SUN) } else if f.muted { (0.0, SPEAKER_MUTE) } else { (f.vol, SPEAKER) };
                    let (y, (x, len)) = (b.y + b.h / 2.0, line(b));
                    s.icon(kit, icon, Rect::new(b.x + 3.0, y - 9.0, 18.0, 18.0), S, SOFT.mix(WHITE, h))?;
                    // thicker than the tabs' sliders: it is there to be moved
                    let th = 8.0 + 4.0 * h;
                    let all = Rect::new(x, y - th / 2.0, len, th);
                    s.fill(all, th / 2.0, white(0.16))?;
                    if v > 0.0 {
                        s.fill(Rect { w: (len * v.min(1.0)).max(th), ..all }, th / 2.0, MINT)?;
                    }
                    let said = format!("{:.0}%", v * 100.0);
                    self.to_right(kit, s, &said, Font { size: 13.0, ..TIME }, b.x + b.w - 3.0, y - 7.7, 15.4, WHITE)?;
                }
            }
        }
        if left {
            let big = Font { size: 40.0, weight: 700, spacing: -0.5, tabular: true, mono: false };
            let (x, right) = (o.0 + 20.0, o.0 + w - 20.0);
            let small = font(13.5, 600);
            // on a small display the time gives way to what is beside it
            let sky = f.temp.as_ref().map_or(0.0, |t| kit.measure(t, Font { size: 17.0, ..TIME }) + 26.0);
            let room = right - x - sky.max(kit.measure(&f.side.day, small)) - 14.0;
            let big = Font { size: 40.0 * (room / kit.measure(&f.time, big)).min(1.0), ..big };
            s.text(kit, &f.time, big, x, o.1 + 13.0, 48.0, 1000.0, false, WHITE)?;
            self.to_right(kit, s, &f.side.day, small, right, o.1 + 42.0, 0.0, SOFT)?;
            if let Some(t) = &f.temp {
                let deg = Font { size: 17.0, ..TIME };
                self.to_right(kit, s, t, deg, right, o.1 + 18.0, 0.0, WHITE)?;
                if let Some(sky) = f.side.sky {
                    s.icon(kit, sky, Rect::new(right - kit.measure(t, deg) - 26.0, o.1 + 18.0, 20.0, 20.0), S, MINT)?;
                }
            }
        }
        s.end()
    }

    fn next_prayer(&self, kit: &Kit, s: &Surface, b: Rect, f: &Facts, h: f32, p: f32) -> Result<()> {
        let grown = b.inset(2.5 * p - 2.0 * h);
        let from = |c: Rgba, a: f32| theme::paint(c).alpha(a + 0.06 * h);
        s.linear(grown, 16.0, grown, 160.0, &[(0.0, from(Rgba(48.0, 180.0, 140.0, 1.0), 0.34)), (1.0, from(Rgba(48.0, 180.0, 140.0, 1.0), 0.12))])?;
        s.ring(kit, grown, 16.0, grown.inset(0.7), 15.3, white(0.06 + 0.06 * h))?;
        let (x, right, mid) = (b.x + 14.0, b.x + b.w - 14.0, b.y + b.h / 2.0);
        let Some(v) = &f.prayer else {
            let small = font(13.0, 400);
            return self.middle(kit, s, b, "جاري تحميل مواقيت الصلاة…", small, mid - kit.line(small) / 2.0, DIM);
        };
        self.to_right(kit, s, "الصلاة القادمة", font(12.0, 600), right, mid - 30.0, 0.0, GOLD)?;
        self.to_right(kit, s, v.name, font(24.0, 700), right, mid - 11.0, 0.0, WHITE)?;
        // alone in the piece it has room for the date
        if b.h > 100.0 {
            self.to_right(kit, s, &v.hijri, font(13.0, 500), right, b.y + b.h - 30.0, 0.0, SOFT)?;
        }
        s.text(kit, &v.left, Font { size: 27.0, weight: 700, spacing: -0.3, tabular: true, mono: false }, x, mid - 30.0, 34.0, 1000.0, false, WHITE)?;
        s.text(kit, &v.at, font(13.0, 500), x, mid + 8.0, 0.0, 1000.0, false, SOFT)
    }

    fn big_match(&self, kit: &Kit, s: &Surface, b: Rect, f: &Facts, h: f32, p: f32) -> Result<()> {
        let Some(v) = &f.matches else { return Ok(()) };
        tile(kit, s, b, h * 0.67, p, false)?;
        let m = &v.big;
        for (i, side) in m.sides.iter().enumerate() {
            self.crest(s, &side.id, if i == 0 { b.x + 16.0 } else { b.x + b.w - 16.0 - CREST_BIG }, b.y + (b.h - CREST_BIG) / 2.0, true)?;
        }
        let (said, under, c) = match m.stage {
            Stage::Soon if v.when.1.is_empty() => (v.when.0.clone(), "", SOFT),
            Stage::Soon => (v.when.1.clone(), v.when.0.as_str(), SOFT),
            Stage::Live => (score(m), m.clock.as_str(), MINT),
            Stage::Over => (score(m), "Full time", SOFT),
        };
        let big = Font { size: if m.stage == Stage::Soon { 18.0 } else { 28.0 }, weight: 700, ..TIME };
        let room = b.w - 2.0 * (CREST_BIG + 20.0);
        let small = font(11.0, 500);
        let league = kit.cut(&m.league, small, room, 1);
        self.middle(kit, s, b, &league, small, b.y + 11.0, SOFT)?;
        self.middle(kit, s, b, &said, big, b.y + 41.0 - kit.line(big) / 2.0, WHITE)?;
        self.middle(kit, s, b, under, font(12.5, 600), b.y + 57.0, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_inside_its_piece_and_apart() {
        for (matches, inbox, bright, w) in [(true, true, true, W), (false, false, false, W), (false, true, true, LEAST)] {
            let f = Facts { matches: matches.then(Default::default), inbox: inbox.then(Default::default), sys: system::View { bright: bright.then_some(50), ..Default::default() }, ..Default::default() };
            for left in [true, false] {
                let all = places(left, w, &f);
                for (i, (t, b)) in all.iter().enumerate() {
                    assert!(b.x >= 10.0 && b.y >= 10.0 && b.x + b.w <= w - 10.0 && b.y + b.h <= H - 10.0, "{t:?} {b:?}");
                    let (x, y) = b.center();
                    assert_eq!(hit(left, w, &f, x, y), Some(*t));
                    assert!(all[..i].iter().all(|(_, a)| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y), "{t:?} lies over another");
                }
            }
            let (x, len) = line(places(false, w, &f).last().unwrap().1);
            assert!((along(Target::Volume, w, &f, x + len / 2.0) - 0.5).abs() < 0.001 && along(Target::Volume, w, &f, 0.0) == 0.0);
        }
    }
}