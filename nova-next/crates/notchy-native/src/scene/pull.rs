// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Boost's button, and what is seen while it works: it shrinks to a ball that pulls drops out of the
//! Memory card's bar, then opens again with a tick.
use super::*;

/// How long after the end there is still something to see, in seconds.
pub const AFTER: f32 = 2.4;
const TICK: [&str; 1] = ["M5 12.5 10 17.5 19.5 7"];
/// One drop's way, and how often each one goes, in seconds.
const WAY: f32 = 0.5;
const EVERY: f32 = 1.1;
const DROPS: usize = 26;

fn quart(v: f32) -> f32 {
    1.0 - (1.0 - v.clamp(0.0, 1.0)).powi(4)
}
fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}
/// Always the same number, 0..1, for the same `i`.
fn by_chance(i: usize) -> f32 {
    ((i as f32 * 127.1).sin() * 43758.547).rem_euclid(1.0)
}
/// The button's width beside its height, 1 all of it and 0 a ball: `t` since the press, `d` since the end.
fn width(t: f32, d: Option<f32>) -> f32 {
    match d {
        None => 1.0 - quart(t / 0.35),
        Some(d) if d < 0.7 => 1.0 - (-6.0 * d / 0.7).exp() * (9.0 * d / 0.7).cos(),
        _ => 1.0,
    }
}

/// What moves in the System tab `r` while it works: the cards' second row, and the ring around the button.
pub fn pull_box(r: Rect) -> Rect {
    let h = system_row(r);
    Rect::new(r.x + 8.0, 62.0 + h - 16.0, r.w - 16.0, h.max(71.0) + 18.0)
}

impl Scene {
    /// `bar`: the filled part of the Memory card's bar. `side`: which end of the button stays, 0 its left and 1 its right.
    pub(super) fn boost_button(&self, kit: &Kit, s: &Surface, p: Rect, bar: Rect, side: f32, (f, ink): (Font, Rgba), hover: f32, v: &system::View) -> Result<()> {
        let word = |r: Rect, seen: f32| s.text(kit, "Boost", f, p.x + (p.w - kit.measure("Boost", f)) / 2.0, r.y + r.h / 2.0 - kit.line(f) / 2.0, 0.0, 1000.0, false, ink.alpha(seen));
        let Some((t, d)) = v.pull else {
            s.fill(p, p.h / 2.0, MINT)?;
            s.fill(p, p.h / 2.0, white(0.25 * hover))?;
            return word(p, 1.0);
        };
        let w = p.h + (p.w - p.h) * width(t, d);
        let dent = 1.0 - 0.09 * (-((t - 0.05) / 0.09).powi(2)).exp();
        let r = Rect::new(p.x + (p.w - w) * side + w * (1.0 - dent) / 2.0, p.y + p.h * (1.0 - dent) / 2.0, w * dent, p.h * dent);
        let (cx, cy) = r.center();
        if d.is_none() && t > 0.4 {
            s.halo(r, r.h / 2.0, 6.0, MINT.alpha(0.45 + 0.25 * (t * 14.0).sin()))?;
        }
        s.fill(r, r.h / 2.0, MINT)?;
        s.fill(r, r.h / 2.0, white(0.25 * hover))?;
        if let Some(d) = d.filter(|d| *d < 0.8) {
            let (go, wide) = (quart(d / 0.8), 0.5 + 2.0 * (1.0 - quart(d / 0.8)));
            let out = p.h / 2.0 + 0.9 * p.h * go;
            let ring = |r: f32| Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r);
            s.ring(kit, ring(out), out, ring(out - wide), out - wide, MINT.alpha(0.7 * (1.0 - go)))?;
        }

        // the drops: those on their way at the end only fade
        let left = d.map_or(1.0, |d| 1.0 - d / 0.15);
        for i in 0..if left > 0.0 { DROPS } else { 0 } {
            let u = t / EVERY + by_chance(i);
            let (turn, a) = (u.floor(), u.fract() * EVERY / WAY);
            if a >= 1.0 || (turn - by_chance(i)) * EVERY < 0.1 {
                continue;
            }
            let k = i + turn as usize * 31;
            let (x, y, go) = (bar.x + bar.w * (0.3 + 0.7 * by_chance(k + 9)), bar.y + bar.h / 2.0, ease(a));
            let (x, y) = (x + (cx - x) * go + (a * std::f32::consts::PI).sin() * (by_chance(k + 5) - 0.5) * 44.0, y + (cy - y) * go);
            let half = 2.6 * (1.0 - 0.5 * a);
            let c = if i % 4 == 0 { WHITE } else { MINT };
            s.fill(Rect::new(x - half, y - half, 2.0 * half, 2.0 * half), half, c.alpha((4.0 * a).min(1.0) * (1.0 - ((a - 0.85) / 0.15).max(0.0)) * left))?;
        }

        let d = d.unwrap_or(-1.0);
        let seen = (1.0 - ease(t / 0.12)).max(ease((d - AFTER + 0.35) / 0.3));
        if seen > 0.0 {
            word(r, seen)?;
        }
        let tick = ease(d / 0.12) * (1.0 - ease((d - AFTER + 0.55) / 0.2));
        if tick > 0.0 {
            // drawn from its start to its end
            let b = Rect::new(cx - 7.5, cy - 7.5, 15.0, 15.0);
            s.push_box(Rect { w: b.w * quart((d - 0.08) / 0.5) + 0.5, ..b });
            let drawn = s.icon(kit, &TICK, b, Some(3.2), ink.alpha(tick));
            s.pop_box();
            drawn?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_shrinks_and_opens_again() {
        assert_eq!((width(0.0, None), width(5.0, Some(1.0))), (1.0, 1.0));
        assert!(width(0.5, None) == 0.0 && width(3.0, Some(0.0)).abs() < 0.01);
        // it springs a little past its size, never far into what stands beside it
        assert!((0..100).all(|i| (-0.01..1.2).contains(&width(3.0, Some(i as f32 / 100.0)))));
    }
}
