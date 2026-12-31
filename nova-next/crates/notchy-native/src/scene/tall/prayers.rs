// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Prayer in the upright panel: the next one, and the day's times under each other.
use super::*;

const NEXT: f32 = 96.0;
const BELL_AT: Rect = Rect::new(0.0, 356.0, 78.0, 24.0);

pub(super) fn parts(f: &Facts) -> Vec<(Target, Rect)> {
    if f.prayer.is_some() { vec![(Target::Bell, BELL_AT)] } else { vec![] }
}

impl Scene {
    pub(super) fn tall_prayer(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), f: &Facts) -> Result<()> {
        let digits = |size: f32, weight: i32| Font { tabular: true, ..font(size, weight) };
        let Some(v) = &f.prayer else {
            return self.say_mid(kit, s, "جاري تحميل مواقيت الصلاة…", font(13.0, 400), x, y + 215.0, W, DIM);
        };
        let ramadan = v.ramadan.as_deref().map_or(vec![], |t| wrap(kit, t, RAMADAN, W - 28.0));
        let card = s.snap_rect(Rect::new(x, y + TOP, W, NEXT + 16.0 * ramadan.len() as f32));
        s.linear(card, 17.0, card, 160.0, &[(0.0, theme::paint(Rgba(48.0, 180.0, 140.0, 0.30))), (0.7, theme::paint(GOLD.alpha(0.10))), (1.0, theme::paint(white(0.04)))])?;
        s.ring(kit, card, 17.0, card.inset(0.5), 16.5, white(0.08))?;
        s.push_clip(kit, card, 17.0)?;
        s.icon(kit, CRESCENT, Rect::new(card.x - 22.0, card.y - 24.0, 104.0, 104.0), None, GOLD.alpha(0.14))?;
        s.pop();
        let end = x + W - 14.0;
        self.to_right(kit, s, "الصلاة القادمة", font(11.5, 600), end, card.y + 11.0, 0.0, GOLD)?;
        self.to_right(kit, s, v.name, font(20.0, 700), end, card.y + 26.0, 0.0, WHITE)?;
        self.to_right(kit, s, &v.at, digits(12.5, 500), end, card.y + 66.0, 0.0, SOFT)?;
        let left = Font { spacing: -0.4, ..digits(25.0, 700) };
        s.text(kit, &v.left, left, x + 14.0, card.y + 78.0 - kit.line(left), 0.0, 130.0, false, WHITE)?;
        for (i, l) in ramadan.iter().enumerate() {
            self.to_right(kit, s, l, RAMADAN, end, card.y + 88.0 + 16.0 * i as f32, 0.0, GOLD)?;
        }

        let from = card.y + card.h + 8.0;
        let step = ((y + BELL_AT.y - 6.0 - from) / v.rows.len().max(1) as f32).min(34.0);
        let (name, small) = (font(14.0, 600), digits(13.0, 500));
        for (i, row) in v.rows.iter().enumerate() {
            let b = s.snap_rect(Rect::new(x, from + step * i as f32, W, step - 3.0));
            let (c, time) = match row.state {
                prayer::State::Next => (MINT, WHITE),
                prayer::State::Past => (DIM, DIM),
                prayer::State::Later => (WHITE, SOFT),
            };
            if row.state == prayer::State::Next {
                s.fill(b, 10.0, MINT.alpha(0.14))?;
                s.ring(kit, b, 10.0, b.inset(0.5), 9.5, MINT.alpha(0.35))?;
            }
            let at = b.y + (b.h - kit.line(name)) / 2.0;
            self.to_right(kit, s, &row.name, name, b.x + b.w - 12.0, at, 0.0, c)?;
            if row.iftar {
                self.to_right(kit, s, "الإفطار", font(12.0, 600), b.x + b.w - 20.0 - kit.measure(&row.name, name), at + 1.5, 0.0, GOLD)?;
            }
            s.text(kit, &row.time, small, b.x + 12.0, b.y + (b.h - kit.line(small)) / 2.0, 0.0, 100.0, false, time)?;
        }

        let bell = moved(BELL_AT, x, y);
        let (c, small) = (if f.alerts { GOLD } else { SOFT }, font(11.0, 400));
        s.fill(s.snap_rect(bell), 12.0, if f.alerts { GOLD.alpha(0.2) } else { FILL_1 })?;
        self.to_right(kit, s, "التنبيهات", small, bell.x + 51.0, bell.y + 12.0 - kit.line(small) / 2.0, 0.0, c)?;
        s.icon(kit, if f.alerts { BELL } else { BELL_OFF }, Rect::new(bell.x + 55.0, bell.y + 5.5, 13.0, 13.0), S, c)?;
        let date = font(12.5, 500);
        self.to_right(kit, s, &v.hijri, date, x + W, bell.y + 12.0 - kit.line(date) / 2.0, 0.0, SOFT)?;
        self.say_mid(kit, s, &v.foot, font(11.0, 400), x, y + 386.0, W, DIM)
    }
}