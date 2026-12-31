// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The island's own surface: its shadow, glass and edge.
use super::*;

impl Scene {
    pub(super) fn shadows(&self, kit: &Kit, s: &Surface, r: Rect, shape: Rect, fr: &Frame) -> Result<()> {
        let t = fr.shadow;
        // the shadow of a box on the side goes on with it past the edge
        let (r, top) = (if fr.pose == Pose::Top { r } else { shape }, fr.pose == Pose::Top);
        let m = |a: f32, b: f32| a + (b - a) * t;
        // the open island's numbers, or the card's
        let to = |open: f32, card: f32| open + (card - open) * fr.carded;
        // last in the list is lowest
        if t > 0.0 {
            let spread = 0.5 * t;
            s.ring(kit, shape.inset(-spread), fr.r + spread, shape, fr.r, black(to(0.35, 0.4) * t.min(1.0)))?;
            s.shadow(kit, r, fr.r, top, Shadow { y: to(8.0, 24.0) * t, blur: to(14.0, 60.0) * t, spread: to(-6.0, -12.0) * t, color: black(to(0.45, 0.6) * t.min(1.0)) })?;
        }
        // a moving theme shines around it
        if let Some(c) = theme::now().filter(|n| n.live.is_some() && t > 0.0).map(|n| n.glow) {
            s.halo(Rect::new(shape.x - 1.0, shape.y + 2.0, shape.w + 2.0, shape.h + 2.0), fr.r + 1.0, 13.0, c.alpha(0.55 * t.min(1.0)))?;
        }
        s.shadow(kit, r, fr.r, top, Shadow { y: m(6.0, to(1.0, 2.0)), blur: m(18.0, to(3.0, 4.0)), spread: m(-6.0, 0.0), color: black(m(0.45, to(0.18, 0.2))) })
    }

    pub(super) fn surface(&mut self, kit: &Kit, s: &Surface, r: Rect, shape: Rect, fr: &Frame, paint: (f32, Option<(Rgba, f32)>)) -> Result<()> {
        if let Some(clear) = self.veil.filter(|_| matches!(fr.look, Look::Open | Look::Closed)) {
            self.veil = None;
            let done = self.bar_surface(kit, s, r, shape, fr, paint, clear);
            self.veil = Some(clear);
            return done;
        }
        let look = theme::now();
        // every coat has its own soft edge, as in the page: together they make the corners fuller
        let (smoke, hue) = paint;
        s.fill(shape, fr.r, Rgba(20.0, 20.0, 26.0, 0.6 * (1.0 - smoke)))?;
        let shut = TINT_CLOSED.mix(Rgba(11.0, 14.0, 22.0, 0.55), smoke);
        let shut = hue.map_or(shut, |(c, much)| shut.mix(c, much));
        let tint = shut.mix(TINT_OPEN.mix(TINT_CARD, fr.carded), fr.tint.clamp(0.0, 1.0));
        let opened = fr.tint.clamp(0.0, 1.0);
        // (an alert stands still: the effect is the open island's)
        let live = look.as_ref().is_some_and(|t| t.live.is_some()) && self.fx.is_some() && fr.look != Look::Note;
        if let Some(c) = self.plate.filter(|_| live) {
            return s.fill(shape, fr.r, c);
        }
        if live {
            let fx = self.fx.as_ref().unwrap();
            if self.fx_bmp.is_none() {
                self.fx_bmp = Some(s.bitmap_of(&fx.px, fx.w, fx.h)?);
            }
            // (the next song's banner has it whole)
            let by = if fr.peek.opacity > 0.0 { 1.0 } else { fr.inner };
            let (x, y) = Self::fx_at(s, &Frame { inner: by, ..fr.clone() });
            s.image_in(self.fx_bmp.as_ref().unwrap(), Rect::new(x, y, fx.w as f32 / fx.k * by, fx.h as f32 / fx.k * by), shape, fr.r)?;
            if theme::black_closed() {
                theme::on_black(true, || s.fill(shape, fr.r, black(1.0 - opened)))?;
            }
            return Ok(());
        }
        if let Some(t) = look.as_ref().filter(|t| fr.solid || !t.glass) {
            t.surface(s, shape, fr.r, r)?;
        } else if fr.solid {
                s.linear(shape, fr.r, r, 180.0, &[(0.0, Rgba(44.0, 53.0, 55.0, 1.0)), (1.0, Rgba(27.0, 32.0, 34.0, 1.0))])?;
            } else if let Some(g) = &self.glass {
                if self.glass_bmp.is_none() {
                    self.glass_bmp = Some(s.bitmap(g)?);
                }
                // it lies still in the window, wherever the island is drawn in it
                let at = s.at.get();
                let (b, all) = (self.glass_bmp.as_ref().unwrap(), Rect::new(-at.0 as f32 / s.k, -at.1 as f32 / s.k, s.w as f32 / s.k, s.h as f32 / s.k));
                s.image_in(b, all, shape, fr.r)?;
                // thick glass: towards its edge it bends what is behind more and more
                if fr.look == Look::Note {
                    for (width, by) in [(11.0, 1.12), (7.5, 1.3), (4.0, 1.6)] {
                        s.rim_bent(kit, b, all, shape, fr.r, width, by)?;
                    }
                }
            }
        match &look {
            None => s.fill(shape, fr.r, tint)?,
            Some(t) if t.glass && !fr.solid => s.fill(shape, fr.r, t.tint[0].mix(t.tint[1], fr.tint.clamp(0.0, 1.0)))?,
            _ => {}
        }
        let dark = theme::black_closed().then(|| black(1.0 - opened));
        let warn = matches!(fr.look, Look::Alert | Look::Lost);
        if let Some(c) = dark.filter(|_| warn) {
            theme::on_black(true, || s.fill(shape, fr.r, c))?;
        }
        if fr.glow > 0.0 {
            let light = |at: (f32, f32), size: (f32, f32), c: Rgba, end: f32| s.radial(shape, fr.r, (r.x + r.w * at.0, r.y + r.h * at.1), (r.w * size.0, r.h * size.1), &[(0.0, c), (end, c.alpha(0.0))], fr.glow);
            // the first in the page's list is on top
            match fr.look {
                Look::Alert => light((0.5, 0.0), (1.2, 1.2), GOLD.alpha(0.35), 0.65)?,
                Look::Lost => light((0.0, 0.5), (1.2, 1.4), ALARM.alpha(0.3), 0.65)?,
                // the page means one here too, but its rule doesn't hold and none shows
                Look::Card => {}
                _ => {
                    light((0.0, 1.0), (1.2, 0.9), MINT.alpha(0.30), 0.6)?;
                    light((1.0, 0.0), (0.8, 0.7), MINT.alpha(0.14), 0.6)?;
                }
            }
        }
        if let Some(t) = &look {
            if dark.is_some() && opened <= 0.0 && warn {
                return Ok(());
            }
            t.deco(s, shape, fr.r, r)?;
            if !t.light && !t.mono {
                s.linear(shape, fr.r, r, 180.0, &[(0.0, white(0.06)), (0.45, white(0.0))])?;
            }
            if let Some(c) = dark.filter(|_| !warn) {
                theme::on_black(true, || s.fill(shape, fr.r, c))?;
            }
            return self.edge(kit, s, r, shape, fr, t.line_w, if dark.is_some() { t.line.alpha(opened) } else { t.line }, None);
        }
        let (a, end) = if matches!(fr.look, Look::Open | Look::Note | Look::Card) { (0.16, 0.38) } else { (0.06, 0.45) };
        s.linear(shape, fr.r, r, 180.0, &[(0.0, white(a)), (end, white(0.0))])?;
        let e = if theme::classic() { fr.tint } else { 0.0 };
        self.edge(kit, s, r, shape, fr, e, white(0.22 * e), Some(white(0.55 * e)))
    }

    /// The line just inside the island's edge, `e` wide (a theme's, or the classic look's), and the light on its top.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn edge(&self, kit: &Kit, s: &Surface, r: Rect, shape: Rect, fr: &Frame, e: f32, line: Rgba, light: Option<Rgba>) -> Result<()> {
        if e > 0.0 {
            let inner = Rect::new(r.x + e, r.y + e, r.w - 2.0 * e, r.h - 2.0 * e);
            // the top corners are square: the inner edge's top is drawn above the box and cut
            let open_in = match fr.pose {
                Pose::Top => Rect::new(inner.x, shape.y, inner.w, inner.y + inner.h - shape.y),
                p => p.body(inner),
            };
            s.ring(kit, shape, fr.r, open_in, (fr.r - e).max(0.0), line)?;
            if fr.pose == Pose::Top {
                s.fill(Rect::new(inner.x, r.y, inner.w, e), 0.0, line)?;
                if let Some(c) = light {
                    s.fill(Rect::new(r.x, r.y, r.w, e), 0.0, c)?;
                }
            } else {
                match fr.pose {
                    Pose::Left => s.fill(Rect { x: r.x, w: e, ..inner }, 0.0, line)?,
                    Pose::Right => s.fill(Rect { x: r.x + r.w - e, w: e, ..inner }, 0.0, line)?,
                    _ => {}
                }
                // the light on its top edge follows the round corners
                if let Some(c) = light {
                    s.push_box(Rect { h: r.h / 2.0, ..shape });
                    s.ring(kit, shape, fr.r, Rect { y: shape.y + e, ..shape }, fr.r, c)?;
                    s.pop_box();
                }
            }
        }
        Ok(())
    }
}
