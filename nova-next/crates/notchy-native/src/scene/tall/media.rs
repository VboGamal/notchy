// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Media in the upright panel: the cover, the song and its buttons.
use super::*;

pub(super) const BAR_AT: (f32, f32, f32) = (0.0, 304.0, W);
const COVER: Rect = Rect::new((W - 146.0) / 2.0, 72.0, 146.0, 146.0);

pub(super) fn parts(f: &Facts) -> Vec<(Target, Rect)> {
    if !f.has {
        return vec![];
    }
    let round = |x: f32, d: f32| Rect::new(W / 2.0 + x - d / 2.0, 350.0 - d / 2.0, d, d);
    let mut v = vec![(Target::Prev, round(-47.0, 36.0)), (Target::Toggle, round(0.0, 46.0)), (Target::Next, round(47.0, 36.0))];
    if f.dur > 0.0 {
        v.push((Target::Seek, grip(BAR_AT)));
    }
    if f.browser && !crate::startup::store() {
        v.push((Target::PopOut, round(92.0, 30.0)));
    }
    v
}

impl Scene {
    pub(super) fn tall_media(&mut self, kit: &Kit, s: &Surface, (x, y): (f32, f32), fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        if !f.has {
            let b = s.snap_rect(Rect::new(x + W / 2.0 - 38.0, y + 130.0, 76.0, 76.0));
            s.linear(b, 22.0, b, 145.0, &[(0.0, white(0.14)), (1.0, white(0.04))])?;
            s.ring(kit, b, 22.0, b.inset(0.5), 21.5, white(0.15))?;
            s.icon(kit, NOTE, b.inset(23.0), S, DIM)?;
            self.say_mid(kit, s, "Nothing playing", font(16.0, 600), x, y + 222.0, W, WHITE)?;
            let small = font(12.5, 400);
            for (i, l) in wrap(kit, "Play something in Spotify, YouTube or any player and it shows up here.", small, W - 16.0).iter().enumerate() {
                self.say_mid(kit, s, l, small, x, y + 248.0 + 17.0 * i as f32, W, SOFT)?;
            }
            return Ok(());
        }
        let [big, ..] = self.arts(s, fr.open != Layer::IN)?;
        let c = moved(COVER, x, y);
        let (cx, cy) = c.center();
        let k = 0.92 + 0.08 * fr.art;
        s.transform(&about(cx, cy, k, k));
        let a = s.snap_rect(c);
        s.shadow(kit, a, 28.0, false, Shadow { y: 10.0, blur: 26.0, spread: 0.0, color: black(0.4) })?;
        s.ring(kit, a.inset(-0.5), 28.5, a, 28.0, white(0.16))?;
        s.image_rounded(&big, a, 28.0)?;
        s.transform(&Matrix3x2::identity());

        self.say_mid(kit, s, &f.title, font(20.0, 700), x, y + 230.0, W, WHITE)?;
        self.say_mid(kit, s, f.oops.unwrap_or(&f.artist), font(14.0, 500), x, y + 256.0, W, if f.oops.is_some() { ALARM } else { SOFT })?;
        if let Some(l) = &f.lyric {
            self.say_mid(kit, s, l, LYRIC, x, y + 277.0, W, MINT)?;
        }
        if f.dur > 0.0 {
            let h = t.hover[Target::Seek.index()];
            slider(kit, s, (x + BAR_AT.0, y + BAR_AT.1, BAR_AT.2), f.pos / f.dur, h)?;
            // how far it is, for the mouse that is on it
            if h > 0.0 {
                let small = Font { size: 11.0, ..DIGITS };
                s.text(kit, &fmt(f.pos), small, x, y + 312.0, 0.0, 100.0, false, SOFT.alpha(h))?;
                self.to_right(kit, s, &format!("-{}", fmt(f.dur - f.pos)), small, x + W, y + 312.0, 0.0, SOFT.alpha(h))?;
            }
        }
        for (target, b) in parts(f) {
            let (b, h, p) = (moved(b, x, y), t.hover[target.index()], t.press[target.index()]);
            let (cx, cy) = b.center();
            let k = 1.0 + 0.06 * h - 0.14 * p;
            s.transform(&about(cx, cy, k, k));
            match target {
                Target::Toggle => {
                    s.fill(b, b.w / 2.0, MINT.mix(WHITE, 0.18 * h))?;
                    s.icon(kit, if f.playing { PAUSE } else { PLAY }, b.inset(12.0), None, PLAY_INK)?;
                }
                Target::PopOut => {
                    s.fill(b, b.w / 2.0, FILL_1.alpha(0.6 + 0.4 * h))?;
                    s.icon(kit, POPOUT, b.inset(7.5), S, SOFT.mix(WHITE, h))?;
                }
                Target::Prev | Target::Next => {
                    s.fill(b, b.w / 2.0, white(0.14 * h))?;
                    s.icon(kit, if target == Target::Prev { PREV } else { NEXT }, b.inset(8.0), None, WHITE)?;
                }
                _ => {}
            }
            s.transform(&Matrix3x2::identity());
        }
        Ok(())
    }
}