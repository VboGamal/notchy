//! The looks of the closed notch the user can choose in Settings. All stand still until something happens.
use windows::core::Result;

use crate::paint::*;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Face {
    #[default]
    Classic,
    Eyes,
    Black,
    Ring,
    Cat,
    Sound,
    Match,
    Smoke,
    Colour,
}

impl Face {
    /// Its song has the whole notch to itself: nothing of the look's own stands in the way.
    pub fn has_room(self) -> bool {
        !matches!(self, Face::Eyes | Face::Sound)
    }
    pub fn parse(s: &str) -> Face {
        match s {
            "eyes" => Face::Eyes,
            "black" => Face::Black,
            "ring" => Face::Ring,
            "cat" => Face::Cat,
            "sound" => Face::Sound,
            "match" => Face::Match,
            "smoke" => Face::Smoke,
            "colour" => Face::Colour,
            _ => Face::Classic,
        }
    }
}

const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
const DIM: Rgba = Rgba(255.0, 255.0, 255.0, 0.65);
const MINT: Rgba = Rgba(126.0, 240.0, 200.0, 1.0);
const SKY: Rgba = Rgba(138.0, 180.0, 255.0, 1.0);
const FUR: Rgba = Rgba(255.0, 180.0, 92.0, 1.0);
const BROWN: Rgba = Rgba(58.0, 35.0, 16.0, 1.0);
const WORDS: Font = Font { size: 13.0, weight: 600, spacing: 0.0, tabular: true, mono: false };
const SNORE: Font = Font { size: 10.5, weight: 700, spacing: 0.0, tabular: false, mono: false };

pub fn words(kit: &Kit, s: &Surface, r: Rect, said: &str, c: Rgba) -> Result<()> {
    let w = kit.measure(said, WORDS);
    s.text(kit, said, WORDS, r.x + (r.w - w) / 2.0, r.y + (r.h - kit.line(WORDS)) / 2.0, 0.0, 1000.0, false, c)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Awake,
    Happy,
    Asleep,
}

/// Two eyes in the middle; `gaze` -1, 0 or 1 is where the mouse is.
pub fn eyes(kit: &Kit, s: &Surface, r: Rect, mood: Mood, gaze: i8) -> Result<()> {
    let (mid, centre) = (r.y + r.h / 2.0, r.x + r.w / 2.0);
    for x in [centre - 15.0, centre + 15.0] {
        match mood {
            Mood::Awake => {
                s.fill(Rect::new(x - 7.0, mid - 7.0, 14.0, 14.0), 7.0, WHITE)?;
                let px = x + gaze as f32 * 3.2;
                s.fill(Rect::new(px - 3.4, mid - 2.4, 6.8, 6.8), 3.4, Rgba(0.0, 0.0, 0.0, 1.0))?;
            }
            Mood::Happy => s.icon(kit, &["M3 15a10 10 0 0 1 18 0"], Rect::new(x - 8.0, mid - 8.0, 16.0, 16.0), Some(3.6), WHITE)?,
            Mood::Asleep => s.icon(kit, &["M3 10a10 10 0 0 0 18 0"], Rect::new(x - 8.0, mid - 8.0, 16.0, 16.0), Some(3.2), DIM)?,
        }
    }
    if mood == Mood::Asleep {
        s.text(kit, "z z", SNORE, centre + 30.0, mid - kit.line(SNORE) / 2.0 - 2.0, 0.0, 100.0, false, SKY)?;
    }
    Ok(())
}

/// A small cat in a box at `x`.
pub fn cat(kit: &Kit, s: &Surface, x: f32, mid: f32, mood: Mood) -> Result<()> {
    let b = Rect::new(x, mid - 12.0, 24.0, 24.0);
    s.icon(kit, &["M7 22C3.5 22 3 18.5 3 15V3L8 7a10 10 0 0 1 8 0L21 3V15C21 18.5 20.5 22 17 22Z"], b, None, FUR)?;
    let face: &[&str] = match mood {
        Mood::Awake => &["M9.6 13.5a1.6 1.6 0 1 1-3.2 0a1.6 1.6 0 1 1 3.2 0Z", "M17.6 13.5a1.6 1.6 0 1 1-3.2 0a1.6 1.6 0 1 1 3.2 0Z"],
        Mood::Happy => &["M6 14.5a2.4 2.4 0 0 1 4 0", "M14 14.5a2.4 2.4 0 0 1 4 0"],
        Mood::Asleep => &["M6 13a2.8 2.8 0 0 0 4 0", "M14 13a2.8 2.8 0 0 0 4 0"],
    };
    s.icon(kit, face, b, (mood != Mood::Awake).then_some(1.4), BROWN)?;
    if mood == Mood::Asleep {
        s.text(kit, "z z", SNORE, x + 27.0, mid - kit.line(SNORE) / 2.0 - 2.0, 0.0, 100.0, false, SKY)?;
    }
    Ok(())
}

/// How many notifications are new: the notch's end lights up green with the number in it. `r` is the
/// whole notch as it is painted, `right` where its words end (the dots of the microphone and camera
/// come after it), `radius` its corner's.
pub fn count(kit: &Kit, s: &Surface, r: Rect, right: f32, radius: f32, n: usize) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    let end = r.x + r.w;
    lit(s, Rect { x: end - 72.0, w: 72.0, ..r }, (end + 2.0, r.y + r.h - 4.0), (62.0, 62.0))?;
    // a line of light along the bottom, round the corner and up
    let edge = Rect { y: r.y - 60.0, h: r.h + 60.0, ..r };
    s.push_box(Rect { x: end - 56.0, w: 56.0, ..r });
    let done = s.rim_line(kit, edge, radius, 1.2, (end - 52.0, 0.0), (end - 14.0, 0.0), &[(0.0, LIGHT.alpha(0.0)), (1.0, LIGHT.alpha(0.85))]);
    s.pop_box();
    done?;
    number(kit, s, right - 19.0 - (digits(n) - 1.0) * 2.5, r.y + r.h / 2.0, n)
}

/// The same on the screen's side, where its lower end lights up.
pub fn count_side(kit: &Kit, s: &Surface, r: Rect, n: usize) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    let end = r.y + r.h;
    lit(s, Rect { y: end - 64.0, h: 64.0, ..r }, (r.x + r.w / 2.0, end + 4.0), (44.0, 56.0))?;
    number(kit, s, r.x + r.w / 2.0, end - 15.0, n)
}

/// The width of the closed notch's end that the number takes from a song.
pub fn count_room(n: usize) -> f32 {
    if n == 0 { 0.0 } else { 26.0 + 9.0 * digits(n) }
}

const LIGHT: Rgba = Rgba(168.0, 255.0, 208.0, 1.0);

fn said(n: usize) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}
fn digits(n: usize) -> f32 {
    said(n).len() as f32
}
fn lit(s: &Surface, r: Rect, at: (f32, f32), far: (f32, f32)) -> Result<()> {
    let (bright, deep) = (Rgba(61.0, 255.0, 151.0, 0.95), Rgba(25.0, 184.0, 92.0, 0.6));
    s.radial(r, 0.0, at, far, &[(0.0, bright), (0.35, deep), (1.0, Rgba(11.0, 90.0, 44.0, 0.0))], 1.0)
}
/// White on a soft shade of its own, so it is read on the brightest part too.
fn number(kit: &Kit, s: &Surface, x: f32, mid: f32, n: usize) -> Result<()> {
    let (said, f) = (said(n), Font { size: 17.5, weight: 700, spacing: -0.2, tabular: true, mono: false });
    let (x, y) = (x - kit.measure(&said, f) / 2.0, mid - kit.line(f) / 2.0);
    s.text(kit, &said, f, x, y + 1.0, 0.0, 100.0, false, Rgba(0.0, 40.0, 18.0, 0.55))?;
    s.text(kit, &said, f, x, y, 0.0, 100.0, false, Rgba(255.0, 255.0, 255.0, 1.0))
}

/// A ring filled clockwise from the top: dots close enough to be one line.
pub fn ring(s: &Surface, x: f32, y: f32, part: f32, c: Rgba) -> Result<()> {
    const DOTS: usize = 60;
    let lit = (part.clamp(0.0, 1.0) * DOTS as f32).round() as usize;
    for i in 0..DOTS {
        let (sin, cos) = (i as f32 / DOTS as f32 * std::f32::consts::TAU).sin_cos();
        s.fill(Rect::new(x + sin * 8.5 - 1.5, y - cos * 8.5 - 1.5, 3.0, 3.0), 1.5, if i < lit { c } else { Rgba(70.0, 70.0, 74.0, 1.0) })?;
    }
    Ok(())
}

/// The bars of the sound line: how tall each is, for how loud it is (0..1) at time `t`.
fn heights(level: f32, t: f32) -> impl Iterator<Item = f32> {
    let loud = level.clamp(0.0, 1.0).sqrt();
    (0..32).map(move |i| {
        let i = i as f32;
        // quiet at both ends
        let shape = (i / 31.0 * std::f32::consts::PI).sin().max(0.0);
        let wobble = (i * 1.7 + t * 9.0).sin() * (i * 0.6 - t * 5.0).sin();
        2.0 + 18.0 * loud * shape * wobble.abs()
    })
}

/// The box the sound line stays in.
pub fn line_box(r: Rect) -> Rect {
    Rect::new(r.x + (r.w - 126.0) / 2.0, r.y + r.h / 2.0 - 10.0, 126.0, 20.0)
}

fn line_bars(r: Rect, level: f32, t: f32) -> impl Iterator<Item = Rect> {
    let b = line_box(r);
    heights(level, t).enumerate().map(move |(i, h)| Rect::new(b.x + i as f32 * 4.0, b.y + (b.h - h) / 2.0, 2.4, h))
}

/// The line as part of a whole picture.
pub fn line(s: &Surface, r: Rect, level: f32, t: f32) -> Result<()> {
    line_bars(r, level, t).try_for_each(|b| s.fill(b, 1.2, MINT))
}

/// Over a finished picture, straight into the pixels, as the wave is.
pub fn line_over(s: &Surface, r: Rect, level: f32, t: f32) {
    line_bars(r, level, t).for_each(|b| s.pill(b, (1.2, 1.0), MINT));
}

pub fn ball(kit: &Kit, s: &Surface, x: f32, mid: f32) -> Result<()> {
    s.fill(Rect::new(x, mid - 8.0, 16.0, 16.0), 8.0, WHITE)?;
    s.icon(kit, &["M12 6.5l5.2 3.8-2 6.2H8.8l-2-6.2Z"], Rect::new(x, mid - 8.0, 16.0, 16.0), None, Rgba(17.0, 17.0, 17.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_looks() {
        assert_eq!((Face::parse("eyes"), Face::parse("colour"), Face::parse("nothing")), (Face::Eyes, Face::Colour, Face::Classic));
        // silence is a flat line, and it never leaves its box
        assert!(heights(0.0, 1.0).all(|h| h == 2.0));
        assert!(heights(1.0, 0.3).all(|h| (2.0..=20.0).contains(&h)) && (0..10).any(|t| heights(1.0, t as f32 * 0.1).any(|h| h > 8.0)));
    }
}
