// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What the island opens as at the screen's bottom, over a browser: a small bar with the song and the
//! tools, and above it the one that was pressed, in a card.
use super::*;

pub const H: f32 = 60.0;
/// Between the bar and its card.
pub const GAP: f32 = 10.0;
/// A card is drawn where the open island has its tab: from under the row of tabs to its bottom.
const HEAD: f32 = 47.0;
const CARD_R: f32 = 26.0;
pub const SOUND: usize = 3;
const TOOLS: [usize; 6] = [2, SOUND, 4, 5, 6, ALERTS];
const CELL: f32 = 37.0;

/// The bar now; None: the island isn't over a browser's bottom.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct View {
    /// the tool in the card, also while it goes
    pub tool: Option<usize>,
    /// coming (1) or gone (0)
    pub pop: f32,
    /// see-through: the page behind can be read
    pub clear: bool,
}

/// The buttons, from the bar's own corner; where its words are and how wide; and how wide the bar is.
pub fn parts(f: &Facts) -> (Vec<(Target, Rect)>, (f32, f32), f32) {
    let mid = |x: f32, d: f32| Rect::new(x, (H - d) / 2.0, d, d);
    let (words, mut x) = if f.has { ((61.0, if f.inbox.is_some() { 156.0 } else { 196.0 }), 0.0) } else { ((24.0, 132.0), 0.0) };
    x += words.0 + words.1 + 10.0;
    let mut v = vec![];
    if f.has {
        v.extend([(Target::Prev, mid(x, 32.0)), (Target::Toggle, mid(x + 36.0, 36.0)), (Target::Next, mid(x + 76.0, 32.0))]);
        x += 108.0 + 12.0;
    }
    for i in TOOLS.into_iter().filter(|i| *i != ALERTS || f.inbox.is_some()) {
        v.push((Target::Tab(i), mid(x, CELL)));
        x += CELL + 2.0;
    }
    (v, words, x + 10.0)
}
/// Width, height, corner radius.
pub fn size(f: &Facts) -> (f32, f32, f32) {
    (parts(f).2, H, H / 2.0)
}
/// What is under the mouse on the open bar, in the window's coordinates from the bar's top.
pub fn hit(f: &Facts, x: f32, y: f32) -> Option<Target> {
    let (v, _, w) = parts(f);
    v.into_iter().find(|(_, b)| b.has(x - (WIN_W - w) / 2.0, y)).map(|p| p.0)
}

/// How far above the bar's top the card's coordinates start: there it is where the open island is.
pub const LIFT: f32 = GAP + OPEN.1;
/// A tool's card, in the open island's coordinates.
pub fn card(tool: usize, f: &Facts) -> Rect {
    let (w, h) = if tool == SOUND { (276.0, if f.sys.bright.is_some() { 98.0 } else { 58.0 }) } else { (OPEN.0, OPEN.1 - HEAD) };
    Rect::new((WIN_W - w) / 2.0, OPEN.1 - h, w, h)
}
/// The Sound card's two bars. A display whose light can't be set from here has the volume alone.
pub fn levels(f: &Facts) -> Vec<(Target, Rect)> {
    let c = card(SOUND, f);
    let all: &[Target] = if f.sys.bright.is_some() { &[Target::Bright, Target::Volume] } else { &[Target::Volume] };
    all.iter().enumerate().map(|(n, t)| (*t, Rect::new(c.x + 14.0, c.y + 9.0 + 40.0 * n as f32, c.w - 28.0, 40.0))).collect()
}
/// A level's line in its box: from where, and how long.
fn line(b: Rect) -> (f32, f32) {
    (b.x + 34.0, b.w - 34.0 - 48.0)
}
/// How far along that level the mouse is, 0..1.
pub fn along(t: Target, f: &Facts, x: f32) -> f32 {
    levels(f).into_iter().find(|p| p.0 == t).map_or(0.0, |(_, b)| ((x - line(b).0) / line(b).1).clamp(0.0, 1.0))
}

/// Over the page itself, words and icons stand on a soft dark edge of their own.
const EDGE: [(f32, f32); 8] = [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
const SHADE: Rgba = Rgba(16.0, 18.0, 30.0, 0.34);
/// One line of words.
#[allow(clippy::too_many_arguments)]
fn say(kit: &Kit, s: &Surface, clear: bool, t: &str, font: Font, x: f32, y: f32, w: f32, c: Rgba) -> Result<()> {
    if clear {
        for (dx, dy) in EDGE {
            s.text(kit, t, font, x + dx, y + dy, 0.0, w, false, SHADE)?;
        }
    }
    s.text(kit, t, font, x, y, 0.0, w, false, c)
}
fn sign(kit: &Kit, s: &Surface, clear: bool, icon: &[&'static str], b: Rect, stroke: Option<f32>, c: Rgba) -> Result<()> {
    if clear {
        for (dx, dy) in EDGE {
            s.icon(kit, icon, Rect { x: b.x + dx, y: b.y + dy, ..b }, stroke, SHADE)?;
        }
    }
    s.icon(kit, icon, b, stroke, c)
}
/// The same edge under a whole picture of words: its dark, blurred cover, at half its size.
fn shade(s: &Surface) -> Pixels {
    let (row, w, h) = (s.w as usize * 4, s.w as usize / 2, s.h as usize / 2);
    let mut a: Vec<f32> = s.pixels().chunks_exact(row * 2).take(h).flat_map(|two| {
        (0..w).map(move |x| [x * 8 + 3, x * 8 + 7, row + x * 8 + 3, row + x * 8 + 7].iter().map(|i| two[*i] as u32).sum::<u32>() as f32 / 1020.0)
    }).collect();
    blur::blur::<1>(&mut a, w, h, 1.6 * s.k / 2.0);
    let px = a.iter().flat_map(|a| {
        let a = (a * 2.2).min(1.0) * 0.8;
        [SHADE.2 * a, SHADE.1 * a, SHADE.0 * a, 255.0 * a].map(|v| v.round() as u8)
    }).collect();
    Pixels { w, h, px }
}
/// A tool drawn aside: which, see-through or not, where its window's corner was, and what lies under its words.
pub struct Picture(usize, bool, (i32, i32), ID2D1Bitmap, Option<ID2D1Bitmap>);

impl Scene {
    /// The bar's and its card's paint, in place of the open island's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bar_surface(&mut self, kit: &Kit, s: &Surface, r: Rect, shape: Rect, fr: &Frame, paint: (f32, Option<(Rgba, f32)>), clear: bool) -> Result<()> {
        let (opened, looks) = (fr.tint.clamp(0.0, 1.0), theme::now().is_some());
        if clear && looks && opened > 0.0 {
            s.push_opacity(Rect::new(0.0, 0.0, WIN_W, WIN_H), 1.0 - 0.36 * opened);
        } else if clear && opened > 0.0 {
            // nothing behind it: the page is seen as it is, not a picture of it
            let much = if r.h > 110.0 { 0.76 } else { 0.62 };
            s.fill(shape, fr.r, TINT_CLOSED.mix(Rgba(16.0, 18.0, 30.0, much), opened))?;
            s.linear(shape, fr.r, r, 180.0, &[(0.0, white(0.10 * opened)), (0.4, white(0.0))])?;
            return s.ring(kit, shape, fr.r, shape.inset(0.7), fr.r - 0.7, white(0.14 * opened));
        }
        self.surface(kit, s, r, shape, fr, paint)?;
        if clear && looks && opened > 0.0 {
            s.pop();
        } else if !looks {
            // with the open island's own tint this makes .86
            s.fill(shape, fr.r, Rgba(16.0, 18.0, 30.0, 0.7 * opened))?;
        }
        Ok(())
    }

    /// The bar's own words and buttons. They stay in its middle while it grows.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bar(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts, v: View, t: &Touch) -> Result<()> {
        let (all, words, w) = parts(f);
        let o = (s.snap(r.x + (r.w - w) / 2.0), s.snap((r.h - H) / 2.0));
        let (x, soft) = (o.0 + words.0, if v.clear { white(0.9) } else { SOFT });
        // the wheel's volume is said for a moment, as on the open island
        let turned = f.temp.as_deref() == Some("Volume");
        let (top, under, big) = if f.has {
            let [.., mid] = self.arts(s, fr.open != Layer::IN)?;
            let a = s.snap_rect(Rect::new(o.0 + 9.0, o.1 + 9.0, 42.0, 42.0));
            s.ring(kit, a.inset(-0.5), 14.5, a, 14.0, white(0.16))?;
            s.image_rounded(&mid, a, 14.0)?;
            (f.title.as_str(), if turned { format!("Volume {}", f.time) } else { f.oops.unwrap_or(&f.artist).into() }, Font { size: 14.5, ..TITLE })
        } else {
            (f.time.as_str(), if turned { "Volume".into() } else { f.side.day.clone() }, Font { size: 20.0, weight: 700, ..TIME })
        };
        let small = font(12.0, 500);
        let y = o.1 + (H - kit.line(big) - 1.0 - kit.line(small)) / 2.0;
        say(kit, s, v.clear, top, big, x, y, words.1, WHITE)?;
        say(kit, s, v.clear, &under, small, x, y + kit.line(big) + 1.0, words.1, soft)?;
        for (target, b) in all {
            let b = Rect { x: b.x + o.0, y: b.y + o.1, ..b };
            let ((cx, cy), h, p) = (b.center(), t.hover[target.index()], t.press[target.index()]);
            let k = match target { Target::Tab(_) => 1.0 + 0.18 * h, _ => 1.0 + 0.08 * h } - 0.1 * p;
            s.transform(&about(cx, cy, k, k));
            match target {
                Target::Toggle => {
                    s.fill(b, b.w / 2.0, MINT.mix(WHITE, 0.18 * h))?;
                    s.icon(kit, if f.playing { PAUSE } else { PLAY }, b.inset(9.0), None, PLAY_INK)?;
                }
                Target::Tab(i) => {
                    let on = v.tool == Some(i);
                    if on {
                        s.fill(b, 12.5, white(0.18 * v.pop))?;
                    }
                    s.fill(b, 12.5, MINT.alpha(h))?;
                    let icon = [CLOCK, SPEAKER, PULSE, PAGE, CLIP, BELL][TOOLS.iter().position(|n| *n == i).unwrap_or(0)];
                    sign(kit, s, v.clear && h <= 0.0, icon, b.inset(8.5), S, WHITE.mix(PLAY_INK, h))?;
                }
                _ => {
                    s.fill(b, b.w / 2.0, white(0.14 * h))?;
                    sign(kit, s, v.clear, if target == Target::Prev { PREV } else { NEXT }, b.inset(7.5), None, WHITE)?;
                }
            }
            s.transform(&Matrix3x2::identity());
        }
        Ok(())
    }

    /// The pressed tool above the bar: it rises out of it, and goes the way it came.
    pub(super) fn bar_card(&mut self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, v: View, t: &Touch) -> Result<()> {
        let Some(tool) = v.tool.filter(|_| v.pop > 0.0) else {
            self.tool_pic = None;
            return Ok(());
        };
        let still = v.pop >= 1.0;
        // from the bar's bottom, which stays where it is while the bar closes
        let (at, px) = (s.at.get(), |v: f32| (v * s.k).round() as i32);
        s.at.set((at.0, at.1 + px(fr.h - H - LIFT + 14.0 * (1.0 - v.pop))));
        let c = s.snap_rect(card(tool, f));
        let k = 0.94 + 0.06 * v.pop;
        // it grows from the middle of its bottom
        let now = Rect::new(c.x + c.w * (1.0 - k) / 2.0, c.y + c.h * (1.0 - k), c.w * k, c.h * k);
        let look = Frame { look: Look::Open, w: c.w, h: c.h, r: CARD_R.min(fr.r), tint: 1.0, shadow: 1.0, carded: 0.0, glow: 0.0, party: None, open: Layer::IN, ..fr.clone() };
        s.transform(&Matrix3x2::identity());
        if !still {
            s.push_opacity(Rect::new(0.0, 0.0, WIN_W, WIN_H), v.pop);
        }
        self.shadows(kit, s, now, now, &look)?;
        self.surface(kit, s, now, now, &look, (0.0, None))?;
        // a tab as it is drawn for the open island knows nothing of the page under it
        let shaded = v.clear && tool != SOUND;
        if still && !shaded {
            s.push_clip(kit, c, look.r)?;
            self.bar_tool(kit, s, c, &look, f, tool, v.clear, t)?;
            s.pop();
        } else {
            if still || !self.tool_pic.as_ref().is_some_and(|p| (p.0, p.1) == (tool, v.clear)) {
                let aside = self.take_aside(kit, s)?;

                let to = s.at.get();
                aside.at.set(to);
                aside.begin();
                let drawn = self.bar_tool(kit, &aside, c, &look, f, tool, v.clear, t);
                aside.end()?;
                aside.at.set((0, 0));
                let under = if shaded { Some(s.bitmap(&shade(&aside))?) } else { None };
                self.tool_pic = Some(Picture(tool, v.clear, to, s.bitmap_of(aside.pixels(), aside.w as usize, aside.h as usize)?, under));
                self.aside = Some(aside);
                drawn?;
            }
            let Some(Picture(.., to, b, under)) = &self.tool_pic else { return Ok(()) };
            s.transform(&about(c.x + c.w / 2.0, c.y + c.h, k, k));
            let all = Rect::new(-to.0 as f32 / s.k, -to.1 as f32 / s.k, s.w as f32 / s.k, s.h as f32 / s.k);
            if let Some(u) = under {
                s.image(u, all, 1.0);
            }
            s.image(b, all, 1.0);
            s.transform(&Matrix3x2::identity());
            if !still {
                s.pop();
            }
        }
        if still {
            self.tool_pic = None;
        }
        s.at.set(at);
        s.transform(&Matrix3x2::identity());
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn bar_tool(&mut self, kit: &Kit, s: &Surface, c: Rect, fr: &Frame, f: &Facts, tool: usize, clear: bool, t: &Touch) -> Result<()> {
        if tool != SOUND {
            let r = Rect { y: 0.0, h: OPEN.1, ..c };
            return self.tab(kit, s, r, &Places::new(kit, r, f, &fr.tabs), fr, f, t);
        }
        for (target, b) in levels(f) {
            let h = t.hover[target.index()];
            let (v, icon) = if target == Target::Bright { (f.sys.bright.unwrap_or(0) as f32 / 100.0, SUN) } else if f.muted { (0.0, SPEAKER_MUTE) } else { (f.vol, SPEAKER) };
            let (y, (x, len)) = (b.y + b.h / 2.0, line(b));
            sign(kit, s, clear, icon, Rect::new(b.x + 3.0, y - 10.0, 20.0, 20.0), S, WHITE)?;
            let th = 8.0 + 4.0 * h;
            let all = Rect::new(x, y - th / 2.0, len, th);
            s.fill(all, th / 2.0, white(if clear { 0.32 } else { 0.16 }))?;
            if v > 0.0 {
                s.fill(Rect { w: (len * v.min(1.0)).max(th), ..all }, th / 2.0, MINT)?;
            }
            let (said, font) = (format!("{:.0}%", v * 100.0), Font { size: 14.0, ..TIME });
            say(kit, s, clear, &said, font, b.x + b.w - 2.0 - kit.measure(&said, font), y - kit.line(font) / 2.0, 100.0, WHITE)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_inside_the_bar_and_apart() {
        for (has, inbox, bright) in [(true, true, true), (true, false, false), (false, true, false), (false, false, true)] {
            let f = Facts { has, inbox: inbox.then(Default::default), sys: system::View { bright: bright.then_some(50), ..Default::default() }, ..Default::default() };
            let (mut all, words, w) = parts(&f);
            // room for its shadow, and for the card beside the window's own edges
            assert!(w <= WIN_W - 24.0 && H + LIFT + 6.0 <= WIN_H, "{w}");
            for (t, b) in &all {
                assert_eq!(hit(&f, (WIN_W - w) / 2.0 + b.center().0, b.center().1), Some(*t));
            }
            let apart = |all: &[(Target, Rect)], r: Rect| {
                for (i, (t, b)) in all.iter().enumerate() {
                    assert!(b.x >= r.x + 9.0 && b.y >= r.y + 9.0 && b.x + b.w <= r.x + r.w - 9.0 && b.y + b.h <= r.y + r.h - 9.0, "{t:?} {b:?}");
                    assert!(all[..i].iter().all(|(_, a)| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y), "{t:?} lies over another");
                }
            };
            all.push((Target::Seek, Rect::new(words.0, 10.0, words.1, 40.0)));
            apart(&all, Rect::new(0.0, 0.0, w, H));
            apart(&levels(&f), card(SOUND, &f));
            let (x, len) = line(levels(&f).last().unwrap().1);
            assert!((along(Target::Volume, &f, x + len / 2.0) - 0.5).abs() < 0.001 && along(Target::Volume, &f, 0.0) == 0.0);
        }
    }
}
