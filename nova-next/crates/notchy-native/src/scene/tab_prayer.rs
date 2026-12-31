// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Prayer tab.
use super::*;

impl Scene {
    pub(super) fn prayer(&self, kit: &Kit, s: &Surface, r: Rect, p: &Places, f: &Facts) -> Result<()> {
        let (left, right) = (r.x + 16.0, r.x + r.w - 16.0);
        let digits = |size: f32, weight: i32| Font { tabular: true, ..font(size, weight) };
        let Some(v) = &f.prayer else {
            let (t, f) = ("جاري تحميل مواقيت الصلاة…", font(13.0, 400));
            return self.to_right(kit, s, t, f, (left + right + kit.measure(t, f)) / 2.0, 149.0 - kit.line(f) / 2.0, 0.0, DIM);
        };
        // the next prayer
        let card = s.snap_rect(Rect::new(left, 54.0, 190.0, 190.0));
        let ends = [(0.0, Rgba(48.0, 180.0, 140.0, 0.30)), (0.7, GOLD.alpha(0.10)), (1.0, white(0.04))].map(|(at, c)| (at, theme::paint(c)));
        // the browser mixes colours with their opacity in them: near enough in small steps
        let stops: Vec<_> = ends.windows(2).flat_map(|e| (0..8).map(move |i| (e[0].0 + (e[1].0 - e[0].0) * i as f32 / 8.0, e[0].1.mix(e[1].1, i as f32 / 8.0)))).chain([ends[2]]).collect();
        s.linear(card, 16.0, card, 160.0, &stops)?;
        s.ring(kit, card, 16.0, card.inset(0.5), 15.5, white(0.08))?;
        s.push_clip(kit, card, 16.0)?;
        s.icon(kit, CRESCENT, Rect::new(left - 20.0, 34.0, 104.0, 104.0), None, GOLD.alpha(0.14))?;
        s.pop();
        let (x, more) = (left + 176.0, p.more());
        self.to_right(kit, s, "الصلاة القادمة", font(11.5, 600), x, 82.6 - more, 0.0, GOLD)?;
        self.to_right(kit, s, v.name, font(22.0, 700), x, 101.0 - more, 0.0, WHITE)?;
        self.to_right(kit, s, &v.left, Font { spacing: -0.52, ..digits(26.0, 600) }, x, 131.0 - more, 0.0, WHITE)?;
        self.to_right(kit, s, &v.at, font(12.0, 400), x, 167.4 - more, 0.0, SOFT)?;
        for (i, l) in p.ramadan.iter().enumerate() {
            self.to_right(kit, s, l, RAMADAN, x, 189.4 - more + i as f32 * 16.0, 0.0, GOLD)?;
        }
        let bell = p.bell();
        self.to_right(kit, s, &v.hijri, font(11.5, 400), x, bell.y + 4.0, 0.0, SOFT)?;
        s.fill(s.snap_rect(bell), 12.0, if f.alerts { GOLD.alpha(0.2) } else { FILL_1 })?;
        let c = if f.alerts { GOLD } else { SOFT };
        let small = font(11.0, 400);
        self.to_right(kit, s, "التنبيهات", small, bell.x + 48.5, bell.y + 12.0 - kit.line(small) / 2.0, 0.0, c)?;
        s.icon(kit, if f.alerts { BELL } else { BELL_OFF }, Rect::new(bell.x + 52.5, bell.y + 5.5, 13.0, 13.0), S, c)?;

        // the day's times, two in a row from the right
        let lines = v.rows.len().div_ceil(2) as f32;
        let top = 149.0 - (lines * 36.0 - 6.0 + 24.0) / 2.0;
        for (i, row) in v.rows.iter().enumerate() {
            let b = Rect::new(if i % 2 == 0 { right - 128.0 } else { right - 266.0 }, top + (i / 2) as f32 * 36.0, 128.0, 30.0);
            let (name, time) = match row.state {
                prayer::State::Next => (MINT, WHITE),
                prayer::State::Past => (DIM, DIM),
                prayer::State::Later => (WHITE, SOFT),
            };
            if row.state == prayer::State::Next {
                let b = s.snap_rect(b);
                s.fill(b, 10.0, MINT.alpha(0.14))?;
                s.ring(kit, b, 10.0, b.inset(0.5), 9.5, MINT.alpha(0.35))?;
            }
            let f = font(14.0, 600);
            if row.iftar {
                // too long for its row: the page breaks the name and the time in two
                let (x, h) = (b.x + 118.0, kit.line(f));
                self.to_right(kit, s, &row.name, f, x, b.y + 15.0 - h, 0.0, name)?;
                self.to_right(kit, s, "·", f, x - kit.measure(&format!("{} ", row.name), f), b.y + 15.0 - h, 0.0, GOLD)?;
                self.to_right(kit, s, "الإفطار", f, x, b.y + 15.0, 0.0, GOLD)?;
                let small = digits(13.0, 400);
                for (i, t) in row.time.split(' ').enumerate() {
                    s.text(kit, t, small, b.x + 10.0, b.y + 15.0 + (i as f32 - 1.0) * kit.line(small), 0.0, 1000.0, false, time)?;
                }
                continue;
            }
            self.to_right(kit, s, &row.name, f, b.x + 118.0, b.y + 15.0 - kit.line(f) / 2.0, 0.0, name)?;            s.text(kit, &row.time, digits(13.0, 400), b.x + 10.0, b.y + 15.0 - kit.line(font(13.0, 400)) / 2.0, 0.0, 1000.0, false, time)?;
        }
        // a theme's wide letters are cut before the card
        let (small, y, room) = (font(11.5, 400), top + lines * 36.0 + 2.0, right - 10.0 - (card.x + card.w + 10.0));
        if kit.measure(&v.foot, small) > room {
            return s.text(kit, &v.foot, small, right - 10.0 - room, y, 0.0, room, false, DIM);
        }
        self.to_right(kit, s, &v.foot, small, right - 10.0, y, 0.0, DIM)
    }
}
