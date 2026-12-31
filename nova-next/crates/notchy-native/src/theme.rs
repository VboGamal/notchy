// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The other looks of the island, read from the page's own themes.css: its surface, outline, still
//! decoration and colours. The default look (Liquid) is drawn by scene.rs itself, untouched by this.
//! shortcut: a theme here dresses the compact island (500 x 260); in the page the other themes also
//! keep the older, wider layout. Give them one of their own if somebody misses it.
use std::{cell::{Cell, RefCell}, rc::Rc};

use crate::{fx, paint::*};

/// A length: so many px, or a part of the box.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Len {
    Px(f32),
    Part(f32),
}
impl Len {
    fn of(self, whole: f32) -> f32 {
        match self {
            Len::Px(v) => v,
            Len::Part(v) => v * whole,
        }
    }
}

/// One layer of a CSS background.
#[derive(Clone, PartialEq, Debug)]
enum Coat {
    Flat(Rgba),
    /// linear-gradient(180deg, ...)
    Down(Vec<(f32, Rgba)>),
    /// linear-gradient(0deg, colour Npx, transparent Npx): a band at the bottom
    Band(f32, Rgba),
    /// radial-gradient(w h at x y, ...)
    Light([Len; 4], Vec<(f32, Rgba)>),
}

#[derive(Clone, Default, Debug)]
pub struct Theme {
    pub glass: bool,
    pub light: bool,
    pub mono: bool,
    pub ears: bool,
    /// Madar: mint in the prayer card, and a dark box behind the open tab
    mint: bool,
    pub radius: Option<f32>,
    /// over the glass: closed and open
    pub tint: [Rgba; 2],
    pub line: Rgba,
    pub line_w: f32,
    /// moves with the song: the effect under its words while it is open
    pub live: Option<fx::Kind>,
    /// a moving theme's: the light around the island, and the play button's two colours
    pub glow: Rgba,
    pub play: [Rgba; 2],
    text: Rgba,
    soft: Rgba,
    pub hi: Rgba,
    /// the lowest first
    bg: Vec<Coat>,
    deco: Vec<Coat>,
    solid: Vec<Coat>,
}

thread_local! {
    static NOW: RefCell<Option<Rc<Theme>>> = const { RefCell::new(None) };
    static CLOSED: Cell<bool> = const { Cell::new(false) };
    static ON_BLACK: Cell<bool> = const { Cell::new(false) };
    static ACCENT: Cell<Rgba> = const { Cell::new(MINT) };
    static CLASSIC: Cell<bool> = const { Cell::new(false) };
}

pub fn now() -> Option<Rc<Theme>> {
    NOW.with_borrow(|t| t.clone())
}
/// The theme by its name; the default look for "liquid" and for one that isn't there.
pub fn set(name: &str) {
    let css = nova_web::asset("themes.css").map_or(String::new(), |(b, _)| String::from_utf8_lossy(b).into_owned());
    NOW.set(if name == "liquid" { None } else { read(&css, name).map(Rc::new) });
}

/// Notchy's own colour (Halo's mint).
const MINT: Rgba = Rgba(126.0, 240.0, 200.0, 1.0);
/// The user's colour in the default look; a theme has its own. A dark one is made lighter: it is read
/// on dark glass, and dark words are read on it.
pub fn set_accent(c: Option<Rgba>) {
    let c = c.unwrap_or(MINT);
    let light = (0.299 * c.0 + 0.587 * c.1 + 0.114 * c.2) / 255.0;
    ACCENT.set(if light < 0.55 { c.mix(Rgba(255.0, 255.0, 255.0, 1.0), (0.55 - light) / (1.0 - light)) } else { c });
}

/// The look up to 2.4.0 (Settings, Layout): one card, in Windows' own font, with a bright line on its edge.
pub fn set_classic(on: bool) {
    CLASSIC.set(on);
}
pub fn classic() -> bool {
    CLASSIC.get()
}

/// The closed notch wears the theme too (Settings); it is black under every theme otherwise.
pub fn wear_closed(on: bool) {
    CLOSED.set(on);
}
/// There is a theme, and the closed notch is black all the same.
pub fn black_closed() -> bool {
    !CLOSED.get() && NOW.with_borrow(Option::is_some)
}
/// What `f` draws lies on the black closed notch: of the theme only its accent.
pub fn on_black<T>(on: bool, f: impl FnOnce() -> T) -> T {
    let was = ON_BLACK.replace(on);
    let done = f();
    ON_BLACK.set(was);
    done
}
/// The two colours of the song on the closed notch, as light (0..1).
pub fn flow_colors() -> [[f32; 3]; 2] {
    let c = |c: Rgba| [c.0 / 255.0, c.1 / 255.0, c.2 / 255.0];
    NOW.with_borrow(|t| match t {
        None if ACCENT.get() != MINT => [c(ACCENT.get()), c(ACCENT.get().mix(Rgba(255.0, 255.0, 255.0, 1.0), 0.45))],
        None => [c(MINT), c(Rgba(60.0, 140.0, 255.0, 1.0))],
        Some(t) => [c(t.hi), c(if t.glow.3 > 0.0 { t.glow } else { Rgba(t.hi.2, t.hi.0, t.hi.1, 1.0).mix(t.hi, 0.4) })],
    })
}

const ROSE: Rgba = Rgba(131.0, 24.0, 67.0, 1.0);

/// Something moves under the open island's words.
pub fn moving() -> bool {
    NOW.with_borrow(|t| t.as_ref().is_some_and(|t| t.live.is_some()))
}

/// A colour of the default look as the theme has it: every colour passes here on its way to the
/// picture, so the tabs know nothing of themes.
pub fn paint(c: Rgba) -> Rgba {
    NOW.with_borrow(|t| {
        let is = |r, g, b| c.0 == r && c.1 == g && c.2 == b;
        if is(MINT.0, MINT.1, MINT.2) {
            return t.as_ref().map_or(ACCENT.get(), |t| t.hi).alpha(c.3);
        }
        let Some(t) = t else { return c };
        if ON_BLACK.get() {
            return c;
        }
        // a moving one keeps the light box and its dark words: they stand out over anything
        if t.live.is_some() && ((is(255.0, 255.0, 255.0) && c.3 == 0.92) || is(29.0, 29.0, 31.0)) {
            return c;
        }
        if is(255.0, 255.0, 255.0) && c.3 == 1.0 {
            return t.text;
        }
        if is(255.0, 255.0, 255.0) && c.3 == 0.72 {
            return t.soft;
        }
        // the light box behind the open tab, and the tab on it
        if !t.light && is(255.0, 255.0, 255.0) && c.3 == 0.92 {
            return if t.mint { Rgba(0.0, 0.0, 0.0, 0.28) } else { c.alpha(0.2 / 0.92) };
        }
        if is(29.0, 29.0, 31.0) {
            return if t.mint { t.hi } else { t.text };
        }
        // the prayer card's gold and green
        if t.light && is(255.0, 212.0, 121.0) {
            return if c.3 == 1.0 { Rgba(190.0, 24.0, 93.0, 1.0) } else { Rgba(236.0, 72.0, 153.0, c.3) };
        }
        if is(48.0, 180.0, 140.0) && (t.light || t.mint) {
            return if t.light { Rgba(236.0, 72.0, 153.0, c.3 * 0.55) } else { t.hi.alpha(c.3 * 0.55) };
        }
        // on a light surface the white cards and the black shades turn rose
        if t.light && c.0.min(c.1).min(c.2) >= 235.0 && c.3 < 0.6 {
            return ROSE.alpha(c.3);
        }
        if t.light && is(0.0, 0.0, 0.0) {
            return ROSE.alpha(c.3 * 0.4);
        }
        c
    })
}

impl Theme {
    /// The island's surface under everything (without its glass).
    pub fn surface(&self, s: &Surface, shape: Rect, radius: f32, r: Rect) -> windows::core::Result<()> {
        lay(if self.glass { &self.solid } else { &self.bg }, s, shape, radius, r)
    }
    pub fn deco(&self, s: &Surface, shape: Rect, radius: f32, r: Rect) -> windows::core::Result<()> {
        lay(&self.deco, s, shape, radius, r)
    }
}

fn lay(coats: &[Coat], s: &Surface, shape: Rect, radius: f32, r: Rect) -> windows::core::Result<()> {
    for c in coats {
        match c {
            Coat::Flat(c) => s.fill(shape, radius, *c)?,
            Coat::Down(stops) => s.linear(shape, radius, r, 180.0, stops)?,
            Coat::Band(h, c) => {
                s.push_box(Rect::new(shape.x, r.y + r.h - h, shape.w, *h));
                s.fill(shape, radius, *c)?;
                s.pop_box();
            }
            Coat::Light([w, h, x, y], stops) => s.radial(shape, radius, (r.x + x.of(r.w), r.y + y.of(r.h)), (w.of(r.w), h.of(r.h)), stops, 1.0)?,
        }
    }
    Ok(())
}

// ---- the little of CSS that themes.css uses ----
fn read(css: &str, name: &str) -> Option<Theme> {
    let block = css.split(&format!("[data-theme=\"{name}\"] {{")).nth(1)?.split('}').next()?;
    let var = |k: &str| block.split(';').find_map(|l| l.trim().strip_prefix("--th-")?.strip_prefix(k)?.trim_start().strip_prefix(':').map(str::trim));
    let c = |k: &str, or: Rgba| var(k).and_then(color).unwrap_or(or);
    let px = |k: &str| var(k).and_then(|v| v.strip_suffix("px")?.parse::<f32>().ok());
    let white = Rgba(255.0, 255.0, 255.0, 1.0);
    let tint = c("tint", Rgba(0.0, 0.0, 0.0, 0.0));
    Some(Theme {
        glass: var("glass").is_some(),
        light: var("light").is_some(),
        mono: var("font").is_some_and(|f| f.contains("mono")),
        ears: var("ears").is_some(),
        mint: name == "madar",
        radius: px("radius"),
        tint: [tint, c("tint-strong", tint)],
        line: c("line", white.alpha(0.0)),
        line_w: px("line-w").unwrap_or(1.0),
        live: var("fx").and_then(fx::Kind::parse),
        glow: c("glow", white.alpha(0.0)),
        play: [c("play", white), c("play-ink", Rgba(16.0, 16.0, 24.0, 1.0))],
        text: c("text", white),
        soft: c("soft", white.alpha(0.7)),
        hi: c("hi", white),
        bg: coats(var("bg")),
        deco: coats(var("deco")),
        solid: coats(var("solid")),
    })
}

/// Split at the commas that are in no brackets.
fn parts(s: &str) -> Vec<&str> {
    let (mut deep, mut from, mut out) = (0, 0, vec![]);
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => deep += 1,
            ')' => deep -= 1,
            ',' if deep == 0 => {
                out.push(s[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out
}

fn color(s: &str) -> Option<Rgba> {
    if let Some(h) = s.strip_prefix('#') {
        let long: String = if h.len() < 6 { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
        let at = |i: usize| u8::from_str_radix(long.get(i..i + 2)?, 16).ok().map(f32::from);
        return Some(Rgba(at(0)?, at(2)?, at(4)?, at(6).unwrap_or(255.0) / 255.0));
    }
    let v: Vec<f32> = s.strip_prefix("rgba(")?.strip_suffix(')')?.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    (v.len() == 4).then(|| Rgba(v[0], v[1], v[2], v[3]))
}

fn len(s: &str) -> Option<Len> {
    match s.strip_suffix('%') {
        Some(v) => v.parse().ok().map(|v: f32| Len::Part(v / 100.0)),
        None => s.strip_suffix("px")?.parse().ok().map(Len::Px),
    }
}

/// "#fff 60%", "transparent": the colours and where they are; none said: from end to end. One that
/// is transparent has its neighbour's colour (CSS fades colours with their opacity in them).
fn stops(all: &[&str]) -> Vec<(f32, Rgba)> {
    let split = |s: &str| {
        let (c, at) = s.rsplit_once(' ').filter(|(_, at)| at.ends_with('%') || at.ends_with("px")).map_or((s.to_string(), None), |(c, at)| (c.to_string(), len(at)));
        (color(&c), at)
    };
    let mut near = Rgba(0.0, 0.0, 0.0, 0.0);
    all.iter()
        .enumerate()
        .map(|(i, s)| {
            let (c, at) = split(s);
            near = c.unwrap_or(near.alpha(0.0));
            (at.map_or(i as f32 / (all.len() - 1).max(1) as f32, |l| l.of(1.0)), near)
        })
        .collect()
}

fn coats(v: Option<&str>) -> Vec<Coat> {
    let one = |s: &str| {
        if let Some(inner) = s.strip_prefix("radial-gradient(").and_then(|s| s.strip_suffix(')')) {
            let p = parts(inner);
            let l: Vec<Len> = p[0].split_whitespace().filter_map(len).collect();
            return Some(Coat::Light(l.try_into().ok()?, stops(&p[1..])));
        }
        if let Some(inner) = s.strip_prefix("linear-gradient(").and_then(|s| s.strip_suffix(')')) {
            let p = parts(inner);
            let st = stops(&p[1..]);
            return Some(if p[0] == "0deg" { Coat::Band(st[0].0, st[0].1) } else { Coat::Down(st) });
        }
        color(s).map(Coat::Flat)
    };
    // the first in the list is on top
    v.map_or(vec![], |v| parts(v).into_iter().rev().filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_accent_on_black() {
        let (white, mint) = (Rgba(255.0, 255.0, 255.0, 1.0), Rgba(126.0, 240.0, 200.0, 1.0));
        assert!(!black_closed());
        set("nody");
        assert!(black_closed() && paint(white) != white);
        assert_eq!(on_black(true, || paint(white)), white);
        assert!(on_black(true, || paint(mint)) != mint);
        assert!(paint(white) != white);
        wear_closed(true);
        assert!(!black_closed());
        wear_closed(false);
        set("liquid");
    }

    #[test]
    fn every_theme_is_read_whole() {
        let css = String::from_utf8_lossy(nova_web::asset("themes.css").unwrap().0).into_owned();
        for name in nova_core::features::THEMES {
            let t = read(&css, name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(t.glass, !nova_core::features::SOLID_THEMES.contains(name), "{name}");
            assert!(!if t.glass { &t.solid } else { &t.bg }.is_empty(), "{name}: no surface");
            assert!(t.line.3 > 0.0 && t.text.3 == 1.0, "{name}");
        }
        for name in nova_core::features::LIVE_THEMES {
            let t = read(&css, name).unwrap();
            assert!(t.live.is_some() && !t.glass && t.glow.3 == 1.0, "{name}");
        }
        assert!(read(&css, "galaxy").unwrap().live.is_none());
        let t = |n| read(&css, n).unwrap();
        assert_eq!(t("galaxy").bg.len(), 3);
        assert_eq!(t("galaxy").deco.len(), 6);
        assert_eq!(t("snow").deco[0], Coat::Band(3.0, Rgba(232.0, 241.0, 251.0, 0.85)));
        assert_eq!(t("forest").deco[3], Coat::Light([Len::Px(14.0), Len::Px(20.0), Len::Part(0.08), Len::Part(1.1)], vec![(0.6, Rgba(31.0, 77.0, 46.0, 1.0)), (0.62, Rgba(31.0, 77.0, 46.0, 0.0))]));
        assert!(t("retro").mono && t("retro").radius == Some(5.0) && t("cat").ears && t("nody").light);
    }
}
