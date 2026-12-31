// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Timer tab, with the days counted to.
use super::*;

pub const PRESETS: [u32; 4] = [5, 10, 25, 50];
pub(super) const PRESET: Font = Font { size: 14.0, weight: 600, spacing: 0.0, tabular: true, mono: false };
pub(super) const CHIP: f32 = 101.988; // a third of the row, as the page rounds it
/// The Timer tab's buttons: the presets and Focus, then Reset, -, + and Start, then the new day's +.
pub(super) fn timer_parts(kit: &Kit, r: Rect) -> Vec<(Target, Rect)> {
    let (x, y) = (r.x + 162.0, 72.0 + (r.h - OPEN.1).max(54.0 - OPEN.1 + 16.0) / 2.0);
    let focus = 44.0 + kit.measure("Focus", PRESET);
    let w = (322.0 - focus - 24.0) / 4.0;
    let mut v: Vec<_> = (0..4).map(|i| (Target::Preset(i), Rect::new(x + i as f32 * (w + 6.0), y, w, 34.0))).collect();
    v.push((Target::Focus, Rect::new(x + 322.0 - focus, y, focus, 34.0)));
    for (t, at, w) in [(Target::Reset, 0.0, 44.0), (Target::Minus, 50.0, 40.0), (Target::Plus, 96.0, 40.0), (Target::Start, 142.0, 180.0)] {
        v.push((t, Rect::new(x + at, y + 44.0, w, 34.0)));
    }
    v.push((Target::Add, Rect::new(x + 296.0, y + 85.0, 26.0, 22.0)));
    v
}
/// The days' row, and each day in it.
pub(super) fn days_row(r: Rect, v: &timer::View) -> (Rect, Vec<Rect>) {
    let row = Rect::new(r.x + 162.0, 182.0 + (r.h - OPEN.1).max(54.0 - OPEN.1 + 16.0) / 2.0, 322.0, 44.0);
    (row, (0..v.chips.len()).map(|i| Rect { x: row.x + (i as f32 - v.scroll as f32) * (CHIP + 8.0), w: CHIP, ..row }).collect())
}
/// Whether the mouse is over the days, which the wheel then moves.
pub fn over_days(x: f32, y: f32) -> bool {
    days_row(Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1), &timer::View::default()).0.has(x, y)
}
pub(super) fn drop_button(chip: Rect) -> Rect {
    Rect::new(chip.x + chip.w - 34.0, chip.y + 4.0, 30.0, 30.0)
}
/// The form's boxes in the days' row: the name, the date, Add.
pub(super) fn form_boxes(row: Rect) -> [Rect; 3] {
    [(7.0, 119.7), (132.7, 128.0), (266.7, 48.3)].map(|(x, w)| Rect::new(row.x + x, row.y + 7.0, w, 30.0))
}
/// Where the date's calendar opens: under its box.
pub fn form_month(r: Rect) -> (f32, f32) {
    let b = form_boxes(days_row(r, &timer::View::default()).0)[1];
    (b.x, b.y + b.h + 2.0)
}
pub(super) const FORM: Font = font(13.0, 400);
/// The date's words: where each starts, how wide it is; the slashes are the odd ones.
pub(super) fn date_words(kit: &Kit, v: &timer::Form, x: f32) -> Vec<(f32, f32, String)> {
    let [m, d, y] = v.parts();
    let mut x = x + 7.0;
    [m, "/".into(), d, "/".into(), y].into_iter().map(|t| {
        let w = kit.measure(&t, FORM);
        let at = x;
        x += w + 1.0;
        (at, w, t)
    }).collect()
}
pub(super) fn timer_hit(kit: &Kit, parts: &[(Target, Rect)], r: Rect, v: &timer::View, x: f32, y: f32) -> Option<Target> {
    if let Some((t, _)) = parts.iter().find(|(t, b)| b.has(x, y) && !(v.form.open && *t == Target::Add)) {
        return Some(*t).filter(|t| *t != Target::Reset || v.total > 0.0);
    }
    let (row, chips) = days_row(r, v);
    if v.form.open {
        let [name, date, add] = form_boxes(row);
        if date.has(x, y) {
            let words = date_words(kit, &v.form, date.x);
            let part = 1 + (x >= words[2].0 - 2.0) as usize + (x >= words[4].0 - 2.0) as usize;
            return Some(if x >= date.x + 102.0 { Target::FormMonth } else { Target::FormDate(part) });
        }
        return [(Target::FormName, name), (Target::FormAdd, add)].into_iter().find(|(_, b)| b.has(x, y)).map(|(t, _)| t);
    }
    let (chip, _) = v.chips.iter().zip(chips).find(|(_, b)| row.has(x, y) && drop_button(*b).has(x, y))?;
    chip.own.map(Target::Drop)
}
pub(super) fn phase_color(p: Option<Phase>) -> Rgba {
    match p {
        Some(Phase::Focus) => RED,
        Some(Phase::Break) => GREEN,
        None => ORANGE,
    }
}

impl Scene {
    pub(super) fn form(&self, kit: &Kit, s: &Surface, r: Rect, row: Rect, v: &timer::Form, keys: (bool, bool)) -> Result<()> {
        s.push_box(row);
        panel(kit, s, s.snap_rect(row), 13.0)?;
        s.pop_box();
        self.form_in(kit, s, r, form_boxes(row), &DAY, v, keys)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn form_in(&self, kit: &Kit, s: &Surface, r: Rect, [name, date, add]: [Rect; 3], line: &Line, v: &timer::Form, (typing, caret): (bool, bool)) -> Result<()> {
        for b in [name, date] {
            s.fill(s.snap_rect(b), 9.0, black(0.22))?;
        }
        self.write(kit, s, line, r, name.y + 6.2, &v.name, typing && v.at == 0, caret)?;
        let y = date.y + 6.2;
        for (i, (x, w, word)) in date_words(kit, v, date.x).into_iter().enumerate() {
            if typing && i % 2 == 0 && v.at == i / 2 + 1 {
                s.fill(s.snap_rect(Rect::new(x - 1.0, y, w + 2.0, FORM.size + 4.4)), 0.0, PICKED)?;
            }
            s.text(kit, &word, FORM, x, y, 0.0, 1000.0, false, WHITE)?;
        }
        let b = s.snap_rect(Rect::new(date.x + 108.1, date.y + 9.4, 11.2, 11.2));
        s.ring(kit, b, 1.6, b.inset(0.8), 0.8, WHITE)?;
        s.fill(s.snap_rect(Rect::new(b.x, b.y + 2.4, b.w, 0.8)), 0.0, WHITE)?;
        for (x, y) in [(2.4, 4.8), (4.8, 4.8), (7.2, 4.8), (2.4, 7.2), (4.8, 7.2)] {
            s.fill(s.snap_rect(Rect::new(b.x + x, b.y + y, 1.6, 1.6)), 0.0, WHITE)?;
        }
        s.fill(s.snap_rect(add), 9.0, white(0.9))?;
        s.text(kit, "Add", font(13.0, 600), add.x + 12.0, y, 0.0, 1000.0, false, Rgba(29.0, 29.0, 31.0, 1.0))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn timer(&self, kit: &Kit, s: &Surface, r: Rect, p: &Places, v: &timer::View, keys: (bool, bool), t: &Touch) -> Result<()> {
        let (row, chips) = days_row(r, v);
        self.dial(kit, s, r.x + 16.0, row.y - 97.0, v)?;
        for (target, b) in p.presets.iter().filter(|(t, _)| !(v.form.open && *t == Target::Add)) {
            self.timer_button(kit, s, *target, *b, v, t)?;
        }

        // the days counted down to
        s.text(kit, "Countdowns", font(12.0, 500), row.x, row.y - 22.0, 0.0, 1000.0, false, SOFT)?;
        if v.form.open {
            return self.form(kit, s, r, row, &v.form, keys);
        }
        s.push_box(row);
        for (chip, b) in v.chips.iter().zip(chips).filter(|(_, b)| b.x < row.x + row.w && b.x + b.w > row.x) {
            let box_ = s.snap_rect(b);
            panel(kit, s, box_, 13.0)?;
            let (name, f) = (&chip.name, font(12.0, 500));
            if rtl(name) {
                // the page lays it out from the left: what doesn't fit is lost from its start
                let fits = |t: &String| kit.measure(t, f) <= b.w - 38.0;
                let cut = || (1..).map_while(|i| name.char_indices().nth(i)).map(|(i, _)| format!("…{}", &name[i..])).find(fits);
                let t = if fits(name) { name.clone() } else { cut().unwrap_or_default() };
                self.to_right(kit, s, &t, f, b.x + 12.0 + kit.measure(&t, f), b.y + 2.0, 0.0, SOFT)?;
            } else {
                s.text(kit, name, f, b.x + 12.0, b.y + 2.0, 0.0, b.w - 38.0, false, SOFT)?;
            }
            let mut x = b.x + 12.0;
            let (big, small) = (Font { size: 18.0, weight: 300, spacing: -0.3, tabular: false, mono: false }, font(13.0, 400));
            for (word, f, y, c) in [(chip.before, small, 22.8, SOFT), (chip.big.as_str(), big, 18.0, MINT), (chip.after, small, 22.8, SOFT)] {
                if !word.is_empty() {
                    s.text(kit, word, f, x, b.y + y, 0.0, 1000.0, false, c)?;
                    x += kit.measure(word, f);
                }
            }
            if let Some(i) = chip.own {
                let (h, x) = (t.hover[Target::Drop(i).index()], drop_button(b));
                s.fill(s.snap_rect(x), 15.0, FILL_1.alpha(h))?;
                s.icon(kit, CROSS, x.inset(9.0), S, SOFT.mix(WHITE, h))?;
            }
        }
        s.pop_box();
        Ok(())
    }
    /// The ring with the time in it: 100 units drawn 128 px wide.
    pub(super) fn dial(&self, kit: &Kit, s: &Surface, x: f32, y: f32, v: &timer::View) -> Result<()> {
        let middle = |text: &str, f: Font, x: f32, y: f32, c: Rgba| s.text(kit, text, f, x - kit.measure(text, f) / 2.0, y, 0.0, 1000.0, false, c);
        let ring = Rect::new(x, s.snap(y), 128.0, 128.0);
        let (at, u) = (ring.center(), 1.28);
        s.arc(kit, at, 44.0 * u, 6.0 * u, 1.0, ORANGE.alpha(0.16))?;
        if v.part > 0.0 {
            let c = phase_color(v.phase);
            // drop-shadow(0 0 4px), cut off at the ring's own box as an svg is
            let (n, box_) = ((128.0 * s.k).round() as i32, s.snap_rect(ring));
            let glow = Surface::new(kit, n, n, s.k)?;
            glow.begin();
            glow.arc(kit, (64.0, 64.0), 44.0 * u, 6.0 * u, v.part, WHITE)?;
            glow.end()?;
            let mut a: Vec<f32> = glow.pixels().chunks_exact(4).map(|p| p[3] as f32).collect();
            blur::blur::<1>(&mut a, n as usize, n as usize, 4.0 * u * s.k);
            let a: Vec<u8> = a.iter().map(|v| (v + 0.5) as u8).collect();
            s.stamp(&a, n as usize, n as usize, (box_.x * s.k, box_.y * s.k), ORANGE.alpha(0.55))?;
            s.arc(kit, at, 44.0 * u, 6.0 * u, v.part, c)?;
        }
        middle(&fmt(v.left.ceil()), Font { size: 26.0, weight: 600, spacing: -0.52, tabular: true, mono: false }, at.0, y + 39.1, ORANGE)?;
        let state = match (v.running, v.phase) {
            (true, Some(Phase::Focus)) => format!("Focus {}", v.round + 1),
            (true, Some(Phase::Break)) => "Break".into(),
            (true, None) => "Running".into(),
            _ if v.total == 0.0 => "Pick a time".into(),
            _ if v.left < v.total => "Paused".into(),
            _ => "Ready".into(),
        };
        middle(&state, font(11.0, 400), at.0, y + 74.5, DIM)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn timer_button(&self, kit: &Kit, s: &Surface, target: Target, b: Rect, v: &timer::View, t: &Touch) -> Result<()> {
        let middle = |text: &str, f: Font, x: f32, y: f32, c: Rgba| s.text(kit, text, f, x - kit.measure(text, f) / 2.0, y, 0.0, 1000.0, false, c);
        let (h, press) = (t.hover[target.index()], t.press[target.index()]);
        let small = matches!(target, Target::Preset(_) | Target::Focus);
        let (x, y) = b.center();
        let k = 1.0 - press * if small { 0.08 } else if target == Target::Add { 0.0 } else { 0.06 };
        let was = s.scale_about(x, y, k);
        let box_ = s.snap_rect(b);
        let more = FILL_1.mix(white(0.14), h);
        match target {
            Target::Preset(i) => {
                let on = v.total == PRESETS[i] as f32 * 60.0;
                s.fill(box_, 11.0, if on { ORANGE.alpha(0.22) } else { more })?;
                let (n, m) = (PRESETS[i].to_string(), Font { size: 11.0, weight: 500, ..PRESET });
                let w = kit.measure(&n, PRESET);
                let left = x - (w + 1.0 + kit.measure("m", m)) / 2.0;
                s.text(kit, &n, PRESET, left, b.y + 7.8, 0.0, 1000.0, false, if on { ORANGE } else { WHITE })?;
                s.text(kit, "m", m, left + w + 1.0, b.y + 11.0, 0.0, 1000.0, false, if on { ORANGE.alpha(0.7) } else { DIM })?;
            }
            Target::Focus => {
                let on = v.phase.is_some();
                let c = if on { Rgba(42.0, 8.0, 8.0, 1.0) } else { Rgba(255.0, 138.0, 138.0, 1.0) };
                s.fill(box_, 11.0, if on { RED } else { RED.alpha(0.16 + 0.10 * h) })?;
                s.icon(kit, FOCUS, Rect::new(b.x + 12.0, b.y + 9.5, 15.0, 15.0), S, c)?;
                s.text(kit, "Focus", PRESET, b.x + 32.0, b.y + 7.8, 0.0, 1000.0, false, c)?;
            }
            Target::Reset => {
                let c = if v.total > 0.0 { 1.0 } else { 0.38 };
                s.fill(box_, 17.0, more.alpha(c))?;
                s.icon(kit, RESET, Rect::new(b.x + 12.5, b.y + 7.5, 19.0, 19.0), S, white(c))?;
            }
            Target::Start => {
                s.fill(box_, 17.0, ORANGE.alpha(0.24 + 0.08 * h))?;
                let word = if v.running { "Pause" } else if v.left > 0.0 && v.left < v.total { "Resume" } else { "Start" };
                middle(word, font(15.0, 600), x, b.y + 7.0, ORANGE)?;
            }
            Target::Add => {
                s.fill(box_, 8.0, white(0.05 + 0.05 * h))?;
                s.ring(kit, box_, 8.0, box_.inset(1.0), 7.0, white(0.12))?;
                s.icon(kit, PLUS, Rect::new(b.x + 6.5, b.y + 4.5, 13.0, 13.0), S, SOFT.mix(WHITE, h))?;
            }
            _ => {
                s.fill(box_, 17.0, more)?;
                middle(if target == Target::Plus { "+" } else { "−" }, font(19.0, 600), x, b.y + 4.2, WHITE)?;
            }
        }
        if small {
            s.ring(kit, box_, 11.0, box_.inset(0.5), 10.5, white(0.08))?;
        }
        // it holds the window's offset already: transform() would add it again
        unsafe { s.rt.SetTransform(&was) }
        Ok(())
    }
}
