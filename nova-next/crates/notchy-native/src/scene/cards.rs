// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The next song's banner and the card that reminds.
use super::*;

impl Scene {
    /// The next song's banner.
    pub(super) fn peek(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts) -> Result<()> {
        if let Some((m, g)) = f.matches.as_ref().and_then(|m| Some((&m.big, m.goal.as_ref()?))) {
            let (x, total) = (r.x + 79.0, Font { size: 25.0, weight: 700, ..TIME });
            let side = &m.sides[g.side];
            // the score: home, the line between, away
            let said = [m.sides[0].score.to_string(), " - ".into(), m.sides[1].score.to_string()];
            let wide = [0, 1, 2].map(|i| kit.measure(&said[i], total));
            let left = r.x + r.w - 20.0 - wide.iter().sum::<f32>();
            if let Some(t) = fr.party {
                self.cheer(kit, s, r, side, t)?;
            }
            let come = fr.party.map_or(1.0, |t| (t - 1.6) / 0.3).clamp(0.0, 1.0);
            if come <= 0.0 {
                return Ok(());
            }
            s.push_opacity(r, come);
            self.crest(s, &side.id, r.x + 16.0, 14.0, true)?;
            s.text(kit, &format!("GOAL · {}", g.at), Font { spacing: 0.63, ..font(10.5, 600) }, x, 11.387, 13.6, left - x, false, MINT)?;
            s.text(kit, &side.name, Font { spacing: -0.15, ..font(15.0, 600) }, x, 26.988, 18.75, left - x - 8.0, false, WHITE)?;
            s.text(kit, &g.by, font(12.5, 400), x, 47.737, 16.875, left - x - 8.0, false, SOFT)?;
            let (high, turn) = (kit.line(total), fr.party.map_or(1.0, |t| ((t - 1.95) / 0.45).clamp(0.0, 1.0)));
            let (y, turn) = ((r.h - high) / 2.0, 1.0 - (1.0 - turn).powi(3));
            let mut at = left;
            for i in 0..3 {
                if i == g.side * 2 && turn < 1.0 {
                    s.push_box(Rect::new(at, y, wide[i], high));
                    s.text(kit, &(side.score.max(1) - 1).to_string(), total, at, y - high * turn, 0.0, 1000.0, false, WHITE)?;
                    s.text(kit, &said[i], total, at, y + high * (1.0 - turn), 0.0, 1000.0, false, MINT.mix(WHITE, turn))?;
                    s.pop_box();
                } else {
                    s.text(kit, &said[i], total, at, y, 0.0, 1000.0, false, WHITE)?;
                }
                at += wide[i];
            }
            s.pop();
            return Ok(());
        }
        let a = s.snap_rect(Rect::new(r.x + 12.0, 11.0, 54.0, 54.0));
        s.shadow(kit, a, 16.0, false, Shadow { y: 6.0, blur: 18.0, spread: 0.0, color: black(0.45) })?;
        s.ring(kit, a.inset(-0.5), 16.5, a, 16.0, white(0.15))?;
        if !self.art.mid.px.is_empty() {
            let [.., mid] = self.arts(s, fr.peek != Layer::IN)?;
            s.image_rounded(&mid, a, 16.0)?;
        }
        let (x, w) = (r.x + 79.0, r.w - 141.0);
        let small = Font { spacing: 0.63, ..font(10.5, 600) };
        let now = if f.app.is_empty() { "NOW PLAYING".into() } else { format!("NOW PLAYING · {}", f.app.to_uppercase()) };
        s.text(kit, &now, small, x, 11.387, 13.6, w, false, MINT)?;
        s.text(kit, &f.title, Font { spacing: -0.15, ..font(15.0, 600) }, x, 26.988, 18.75, w, false, WHITE)?;
        s.text(kit, &f.artist, font(12.5, 400), x, 47.737, 16.875, w, false, SOFT)?;
        if fr.wave.is_some() || !f.playing {
            self.eq(s, r.x + r.w - 49.0, 29.0, BIG, fr.wave.filter(|_| f.playing), 5)?;
        }
        Ok(())
    }

    /// The card's own buttons, for drawing and for the mouse.
    pub fn card_hit(x: f32, y: f32) -> Option<Target> {
        let left = (WIN_W - card::WIDTH) / 2.0 + 22.0;
        [(Target::Close, left), (Target::Copy, left + 28.0)].into_iter().find(|(_, x0)| Rect::new(*x0, 12.0, 24.0, 24.0).has(x, y)).map(|(t, _)| t)
    }

    /// A verse, dhikr or du'a.
    pub(super) fn reminder(&self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        let Some(c) = &self.card else { return Ok(()) };
        let color = c.item.kind.color();
        let (left, right) = (r.x + 22.0, r.x + r.w - 22.0);
        let small = font(12.0, 600);
        let w = 37.0 + kit.measure(c.item.label(), small);
        s.fill(s.snap_rect(Rect::new(right - w, 13.0, w, 22.0)), 11.0, color.alpha(0.14))?;
        s.icon(kit, MOON, Rect::new(right - 22.0, 18.0, 12.0, 12.0), S, color)?;
        self.to_right(kit, s, c.item.label(), small, right - 28.0, 24.0 - kit.line(small) / 2.0, 0.0, color)?;
        for (target, x, icon, side, w) in [(Target::Close, left, CROSS, 12.0, 2.4), (Target::Copy, left + 28.0, if f.copied { TICK } else { COPY }, 13.0, 2.0)] {
            let h = t.hover[target.index()];
            let b = Rect::new(x, 12.0, 24.0, 24.0);
            s.fill(s.snap_rect(b), 12.0, FILL_1.alpha(h))?;
            let c = if f.copied && target == Target::Copy { Rgba(48.0, 209.0, 88.0, 1.0) } else { DIM.mix(WHITE, h) };
            s.icon(kit, icon, b.inset((24.0 - side) / 2.0), Some(w), c)?;
        }
        // the words in the middle of what is left, whole device rows
        let y = 42.0 + (r.h - 80.0 - c.text_h) / 2.0;
        let at = ((left * s.k).trunc(), (y * s.k).round());
        for (m, c) in &c.marks {
            s.stamp(&m.a, m.w, m.h, (at.0 + m.x as f32, at.1 + m.y as f32), *c)?;
        }
        let from = font(11.5, 400);
        self.to_right(kit, s, &c.item.from, from, r.x + r.w / 2.0 + kit.measure(&c.item.from, from) / 2.0, r.h - 32.0, 0.0, SOFT)?;
        if let Some(p) = fr.left {
            let b = s.snap_rect(Self::time_rect(r));
            s.fill(b, 1.0, white(0.08))?;
            s.fill(Rect { w: b.w * p, ..b }, 1.0, color.alpha(if f.paused { 0.45 } else { 1.0 }))?;
        }
        Ok(())
    }

    pub(super) fn time_rect(r: Rect) -> Rect {
        Rect::new(r.x + 30.0, r.h - 9.0, (r.w - 60.0).max(0.0), 2.0)
    }

    /// The card's running time, over a still card drawn without it: straight into the pixels, as the
    /// wave is. Gives back where it is.
    pub fn time_bar(&self, s: &Surface, fr: &Frame, p: Option<f32>) -> Rect {
        let b = s.snap_rect(Self::time_rect(Rect { x: s.snap(fr.rect().x), ..fr.rect() }));
        if let (Some(p), Some(c)) = (p, &self.card) {
            s.pill(b, (1.0, 1.0), white(0.08));
            s.pill(Rect { w: b.w * p, ..b }, (1.0, 1.0), c.item.kind.color());
        }
        b
    }
}
