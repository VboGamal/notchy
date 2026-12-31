// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The timer in the upright panel, with the days counted to.
use super::*;

const ADD: Rect = Rect::new(W - 26.0, 296.0, 26.0, 22.0);
const NAME: Rect = Rect::new(0.0, 324.0, W, 30.0);
pub(super) const DATE: Rect = Rect::new(0.0, 362.0, 128.0, 30.0);
const DONE: Rect = Rect::new(136.0, 362.0, 48.3, 30.0);

fn day(i: usize) -> Rect {
    Rect::new(0.0, 322.0 + 28.0 * i as f32, W, 24.0)
}
fn drop_at(b: Rect) -> Rect {
    Rect::new(b.x + b.w - 22.0, b.y + 2.0, 20.0, 20.0)
}

pub(super) fn parts(kit: &Kit, v: &timer::View) -> Vec<(Target, Rect)> {
    let w = (W - 18.0) / 4.0;
    let mut l: Vec<_> = (0..4).map(|i| (Target::Preset(i), Rect::new(i as f32 * (w + 6.0), 176.0, w, 34.0))).collect();
    let focus = 44.0 + kit.measure("Focus", PRESET);
    let w = (W - focus - 18.0) / 3.0;
    l.push((Target::Focus, Rect::new(0.0, 216.0, focus, 34.0)));
    for (i, t) in [Target::Reset, Target::Minus, Target::Plus].into_iter().enumerate() {
        l.push((t, Rect::new(focus + 6.0 + i as f32 * (w + 6.0), 216.0, w, 34.0)));
    }
    l.push((Target::Start, Rect::new(0.0, 256.0, W, 34.0)));
    if !v.form.open {
        l.push((Target::Add, ADD));
        l.extend(v.chips.iter().skip(v.scroll).take(3).enumerate().filter_map(|(i, c)| c.own.map(|o| (Target::Drop(o), drop_at(day(i))))));
        return l;
    }
    let words = date_words(kit, &v.form, DATE.x);
    let ends = [words[2].0 - 2.0, words[4].0 - 2.0, DATE.x + 102.0, DATE.x + DATE.w];
    let mut from = DATE.x;
    for (to, t) in ends.into_iter().zip([Target::FormDate(1), Target::FormDate(2), Target::FormDate(3), Target::FormMonth]) {
        l.push((t, Rect { x: from, w: to - from, ..DATE }));
        from = to;
    }
    l.extend([(Target::FormName, NAME), (Target::FormAdd, DONE)]);
    l
}

impl Scene {
    pub(super) fn tall_timer(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), f: &Facts, t: &Touch) -> Result<()> {
        let v = &f.timer;
        self.dial(kit, s, x + (W - 128.0) / 2.0, y + 42.0, v)?;
        for (target, b) in parts(kit, v).into_iter().filter(|(t, _)| matches!(t, Target::Preset(_) | Target::Focus | Target::Reset | Target::Minus | Target::Plus | Target::Start | Target::Add)) {
            self.timer_button(kit, s, target, moved(b, x, y), v, t)?;
        }
        s.text(kit, "Countdowns", font(12.5, 600), x, y + 299.0, 0.0, 1000.0, false, SOFT)?;
        if v.form.open {
            let l = line_for(f, false);
            return self.form_in(kit, s, Rect::new(x + 12.0 - l.x, y, 0.0, 0.0), [NAME, DATE, DONE].map(|b| moved(b, x, y)), &l, &v.form, (f.lists.typing, f.lists.caret));
        }
        if v.chips.is_empty() {
            return s.text(kit, "Press + to count down to a day", font(12.0, 400), x, y + 326.0, 0.0, W, false, DIM);
        }
        for (i, c) in v.chips.iter().skip(v.scroll).take(3).enumerate() {
            let b = moved(day(i), x, y);
            s.fill(s.snap_rect(b), 9.0, white(0.09))?;
            let (name, small, big) = (font(12.5, 500), font(12.0, 400), Font { size: 14.0, ..TIME });
            let mut end = b.x + b.w - if c.own.is_some() { 26.0 } else { 10.0 };
            for (word, f, ink) in [(c.after, small, SOFT), (c.big.as_str(), big, MINT), (c.before, small, SOFT)] {
                end -= kit.measure(word, f);
                s.text(kit, word, f, end, b.y + 12.0 - kit.line(f) / 2.0, 0.0, 1000.0, false, ink)?;
            }
            self.say(kit, s, &c.name, name, b.x + 10.0, b.y + 12.0 - kit.line(name) / 2.0, (end - b.x - 18.0).max(10.0), WHITE)?;
            if let Some(o) = c.own {
                let h = t.hover[Target::Drop(o).index()];
                button(kit, s, drop_at(b), CROSS, 11.0, SOFT.mix(WHITE, h), h)?;
            }
        }
        Ok(())
    }
}