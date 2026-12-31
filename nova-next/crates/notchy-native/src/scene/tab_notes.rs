// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Notes and Clipboard tabs, and what is written in them.
use super::*;

/// How far a list goes, when the mouse is over it: its last first row.
pub fn rows_over(clips: bool, v: &lists::View, x: f32, y: f32) -> usize {
    let r = Rows::new((WIN_W - OPEN.0) / 2.0 + 16.0, clips, v);
    if r.b.has(x, y) { r.n.saturating_sub((r.b.h / 40.0) as usize) } else { 0 }
}
/// The whole clip's text, and how much longer it is than its box.
pub const WHOLE_TEXT: Font = font(12.0, 400);
pub(super) const WHOLE_LINE: f32 = 17.4;
pub(super) fn whole_box(x: f32) -> Rect {
    Rect::new(x + 10.0, 98.0, 450.0, 138.0)
}
pub fn whole_over(kit: &Kit, text: &str) -> f32 {
    (kit.lines(text, WHOLE_TEXT, 444.0 - BAR) as f32 * WHOLE_LINE + 4.0 - 138.0).max(0.0)
}
pub(super) fn row_end(row: Rect, clips: bool) -> Rect {
    if clips { Rect::new(row.x + row.w - 28.0, row.y + 8.0, 22.0, 22.0) } else { Rect::new(row.x + row.w - 36.0, row.y + 4.0, 30.0, 30.0) }
}
pub(super) fn missed_cross(x: f32, open: bool) -> Rect {
    if open { Rect::new(x + 426.0, 64.0, 30.0, 30.0) } else { Rect::new(x + 432.0, 58.0, 30.0, 30.0) }
}
pub(super) fn lists_hit(kit: &Kit, x0: f32, clips: bool, v: &lists::View, x: f32, y: f32) -> Option<Target> {
    if clips && v.full.is_some() {
        return [(Target::Back, 10.0), (Target::FullPin, 396.0), (Target::FullCopy, 430.0)].into_iter().find(|(_, at)| Rect::new(x0 + at, 62.0, 30.0, 30.0).has(x, y)).map(|(t, _)| t);
    }
    let missed = clips && !v.missed.is_empty();
    if missed && Rect::new(x0, 54.0, 468.0, if v.missed_open { 190.0 } else { 38.0 }).has(x, y) {
        return Some(if missed_cross(x0, v.missed_open).has(x, y) { Target::MissedClear } else { Target::Missed });
    }
    if clips && Rect::new(x0 + 434.0, if missed { 96.0 } else { 50.0 }, 30.0, 30.0).has(x, y) {
        return Some(Target::Clear);
    }
    if clips && phone_pill(kit, x0, missed).has(x, y) {
        return Some(Target::Phone);
    }
    if !clips && Rect::new(x0, 54.0, 468.0, 40.0).has(x, y) {
        return Some(Target::Write);
    }
    let rows = Rows::new(x0, clips, v);
    let i = (0..rows.n).find(|i| rows.b.has(x, y) && rows.row(*i).has(x, y))?;
    let end = row_end(rows.row(i), clips);
    if end.has(x, y) {
        return Some(Target::RowEnd(i));
    }
    let whole = clips && v.clips[i].long && Rect { x: end.x - 23.0, ..end }.has(x, y);
    Some(if whole { Target::RowWhole(i) } else { Target::Row(i) })
}
/// The words being written: where they start (they move left when they are too long) and the caret.
pub(super) fn written(kit: &Kit, l: &Line, f: &lists::Field) -> (f32, f32) {
    let w = kit.measure(&f.text, l.font);
    // shortcut: in a line that mixes Arabic and Latin the caret is placed as if it were all the first one
    let part = kit.measure(&f.text[..f.at], l.font);
    let at = if rtl(&f.text) { w - part } else { part };
    ((l.room - 1.0 - at).min(0.0), at)
}
pub(super) const WRITTEN: Font = font(14.0, 400);
/// what is selected in it
pub(super) const PICKED: Rgba = Rgba(0.0, 120.0, 215.0, 0.75);
pub const WRITE: Line = Line { x: 32.0, room: 345.0, font: WRITTEN, hint: "Write a note", faint: DIM };
pub const DAY: Line = Line { x: 179.0, room: 99.7, font: FORM, hint: "Name, like Exam", faint: Rgba(117.0, 117.0, 117.0, 1.0) };
/// The letter of the written line at `x`.
pub fn letter_at(kit: &Kit, l: &Line, f: &lists::Field, x: f32) -> usize {
    let x = x - (WIN_W - OPEN.0) / 2.0 - l.x - written(kit, l, f).0;
    let (w, back) = (kit.measure(&f.text, l.font), rtl(&f.text));
    let off = |i: usize| {
        let p = kit.measure(&f.text[..i], l.font);
        ((if back { w - p } else { p }) - x).abs()
    };
    f.text.char_indices().map(|(i, _)| i).chain([f.text.len()]).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(0)
}

impl Scene {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn write(&self, kit: &Kit, s: &Surface, l: &Line, r: Rect, y: f32, f: &lists::Field, typing: bool, caret_on: bool) -> Result<()> {
        let (left, font, h) = (r.x + l.x, l.font, l.font.size + 4.4);
        s.push_box(Rect::new(left, y - 1.0, l.room, h + 2.0));
        if f.text.is_empty() {
            s.text(kit, l.hint, font, left, y, 0.0, 1000.0, false, l.faint)?;
        }
        let (from, caret) = written(kit, l, f);
        let picked = f.selected();
        if typing && !picked.is_empty() {
            let w = kit.measure(&f.text, font);
            let [a, b] = [picked.start, picked.end].map(|i| kit.measure(&f.text[..i], font));
            let (a, b) = if rtl(&f.text) { (w - b, w - a) } else { (a, b) };
            s.fill(s.snap_rect(Rect::new(left + from + a, y, b - a, h)), 0.0, PICKED)?;
        }
        // Arabic too starts at the left here, as in the page
        self.to_right(kit, s, &f.text, font, left + from + kit.measure(&f.text, font), y, 0.0, WHITE)?;
        if typing && caret_on {
            s.fill(s.snap_rect(Rect::new(left + from + caret, y, 1.0, h)), 0.0, WHITE)?;
        }
        s.pop_box();
        Ok(())
    }

    pub(super) fn lists(&self, kit: &Kit, s: &Surface, r: Rect, clips: bool, v: &lists::View, t: &Touch) -> Result<()> {
        let x = r.x + 16.0;
        let hover = |t_: Target| t.hover[t_.index()];
        // a round button and its icon
        let button = |b: Rect, icon: &'static [&'static str], size: f32, c: Rgba, h: f32| -> Result<()> {
            s.fill(s.snap_rect(b), b.w / 2.0, FILL_1.alpha(h))?;
            s.icon(kit, icon, b.inset((b.w - size) / 2.0), S, c)
        };
        if let Some(f) = v.full.as_ref().filter(|_| clips) {
            let on = v.clips.get(f.at).is_some_and(|c| c.pinned);
            let head = |at: f32| Rect::new(x + at, 62.0, 30.0, 30.0);
            let ink = |t_: Target| SOFT.mix(WHITE, hover(t_));
            button(head(10.0), BACK, 17.0, ink(Target::Back), hover(Target::Back))?;
            s.text(kit, &format!("{} characters", thousands(f.chars)), font(11.0, 400), x + 44.0, 69.8, 0.0, 1000.0, false, DIM)?;
            button(head(396.0), PIN, 17.0, if on { MINT } else { ink(Target::FullPin) }, hover(Target::FullPin))?;
            button(head(430.0), COPIES, 17.0, if f.copied { GREEN } else { ink(Target::FullCopy) }, hover(Target::FullCopy))?;
            let b = whole_box(x);
            let over = whole_over(kit, &f.text);
            s.push_box(b);
            s.text(kit, &f.text, WHOLE_TEXT, b.x + 2.0, b.y + 2.0 - f.scroll.min(over), WHOLE_LINE, 444.0 - BAR, true, WHITE)?;
            scrollbar(s, b, over, f.scroll.min(over))?;
            s.pop_box();
            return Ok(());
        }
        if clips {
            let mut down = 0.0;
            if !v.missed.is_empty() {
                let (open, small) = (v.missed_open, font(12.0, 500));
                let b = s.snap_rect(Rect::new(x, 54.0, 468.0, if open { 190.0 } else { 38.0 }));
                s.fill(b, 12.0, if open { Rgba(35.0, 48.0, 47.0, 1.0) } else { MINT.alpha(0.08) })?;
                s.ring(kit, b, 12.0, b.inset(1.0), 11.0, MINT.alpha(0.22))?;
                let h = hover(Target::MissedClear);
                button(missed_cross(x, open), CROSS, 12.0, SOFT.mix(WHITE, h), h)?;
                if open {
                    s.text(kit, "While you focused", small, x + 12.0, 71.0, 0.0, 1000.0, false, SOFT)?;
                }
                let name = font(14.0, 600);
                for (i, (app, words)) in v.missed.iter().skip(if open { v.missed_at } else { 0 }).take(if open { 6 } else { 1 }).enumerate() {
                    let (mut at, y) = (x + 12.0, if open { 102.8 + i as f32 * 22.0 } else { 63.8 });
                    let right = x + if open { 456.0 } else { 424.0 };
                    let n = v.missed.len().to_string();
                    for (t, c) in [(&n, MINT), (app, WHITE)].into_iter().skip((open || v.missed.len() < 2) as usize).filter(|(t, _)| !t.is_empty()) {
                        self.to_right(kit, s, t, name, at + kit.measure(t, name), y, 0.0, c)?;
                        at += kit.measure(t, name) + 8.0;
                    }
                    if rtl(words) && kit.measure(words, WRITTEN) <= right - at {
                        self.to_right(kit, s, words, WRITTEN, at + kit.measure(words, WRITTEN), y, 0.0, SOFT)?;
                    } else {
                        s.text(kit, words, WRITTEN, at, y, 0.0, right - at, false, SOFT)?;
                    }
                }
                if open {
                    return Ok(());
                }
                down = 46.0;
            }
            s.text(kit, "Copied", font(12.0, 400), x + 4.0, 57.0 + down, 0.0, 1000.0, false, SOFT)?;
            button(Rect::new(x + 434.0, 50.0 + down, 30.0, 30.0), CROSS, 17.0, SOFT.mix(WHITE, hover(Target::Clear)), hover(Target::Clear))?;
            let b = phone_pill(kit, x, down > 0.0);
            s.fill(s.snap_rect(b), 9.0, MINT.alpha(0.15 + 0.12 * hover(Target::Phone)))?;
            s.icon(kit, PHONE, Rect::new(b.x + 10.0, b.y + 6.0, 13.0, 13.0), S, MINT)?;
            s.text(kit, BOTH_WAYS, PHONE_FONT, b.x + 29.0, b.y + (b.h - kit.line(PHONE_FONT)) / 2.0, 0.0, 1000.0, false, MINT)?;
        } else {
            panel(kit, s, s.snap_rect(Rect::new(x, 54.0, 468.0, 40.0)), 12.0)?;
            let (key, small) = ("Ctrl + Alt + N", font(12.0, 400));
            let kw = kit.measure(key, small);
            s.fill(s.snap_rect(Rect::new(x + 444.0 - kw, 64.0, kw + 16.0, 20.0)), 6.0, FILL_1)?;
            s.text(kit, key, small, x + 452.0 - kw, 66.0, 0.0, 1000.0, false, SOFT)?;
            self.write(kit, s, &WRITE, r, 64.8, &v.write, v.typing, v.caret)?;
        }
        let rows = Rows::new(x, clips, v);
        if rows.n == 0 {
            return if clips { s.text(kit, "Copied text shows up here", font(12.0, 400), x + 2.0, rows.b.y + 6.0, 0.0, 1000.0, false, DIM) } else { s.text(kit, "Your notes show up here", font(13.0, 400), x, 106.0, 0.0, 1000.0, false, DIM) };
        }
        s.push_box(rows.b);
        for i in (0..rows.n).filter(|i| rows.row(*i).y < rows.b.y + rows.b.h && rows.row(*i).y > rows.b.y - 38.0) {
            let row = rows.row(i);
            let box_ = s.snap_rect(row);
            let over = hover(Target::Row(i)).max(hover(Target::RowEnd(i))).max(hover(Target::RowWhole(i)));
            s.fill(box_, 12.0, white(0.06 + if clips { 0.04 * over } else { 0.0 }))?;
            s.ring(kit, box_, 12.0, box_.inset(1.0), 11.0, white(0.10))?;
            let end = row_end(row, clips);
            let (text, width) = if clips {
                let c = &v.clips[i];
                let shown = if c.pinned { 1.0 } else { over };
                let h = hover(Target::RowEnd(i));
                if c.pinned {
                    s.icon(kit, &PIN[1..], end.inset(5.0), None, MINT)?;
                }
                // a file is opened, not pinned
                let file = c.phone.is_some_and(|k| k != Kind::Text);
                button(end, if file { OPEN_IT } else { PIN }, 12.0, if c.pinned { MINT } else { SOFT.mix(WHITE, h).alpha(shown) }, h)?;
                let mut from = 0.0;
                if let Some(k) = c.phone {
                    s.icon(kit, kind_icon(k), Rect::new(row.x + 12.0, row.y + 11.5, 15.0, 15.0), S, MINT)?;
                    let small = font(11.0, 400);
                    from = kit.measure("Phone", small) + 12.0;
                    s.text(kit, "Phone", small, end.x - if c.long { 23.0 } else { 0.0 } - from + 4.0, row.y + 12.0, 0.0, 1000.0, false, DIM)?;
                }
                if c.long && over > 0.0 {
                    let h = hover(Target::RowWhole(i));
                    button(Rect { x: end.x - 23.0, ..end }, WHOLE, 12.0, SOFT.mix(WHITE, h).alpha(over), h)?;
                }
                (&c.text, row.w - 54.0 - if c.long && (!c.pinned || over > 0.0 || c.phone.is_some()) { 23.0 } else { 0.0 } - if c.phone.is_some() { from + 23.0 } else { 0.0 })
            } else {
                s.fill(s.snap_rect(Rect::new(row.x, row.y + 0.8, row.w - 42.0, 36.4)), 10.0, white(0.08 * hover(Target::Row(i))))?;
                let h = hover(Target::RowEnd(i));
                button(end, CROSS, 17.0, SOFT.mix(WHITE, h), h)?;
                (&v.notes[i], row.w - 66.0)
            };
            let c = if !clips && v.copied.contains(&i) { GOOD } else { WHITE };
            let left = row.x + if clips && v.clips[i].phone.is_some() { 35.0 } else { 12.0 };
            if clips && rtl(text) && kit.measure(text, WRITTEN) <= width {
                // the page keeps the clips on the left
                self.to_right(kit, s, text, WRITTEN, left + kit.measure(text, WRITTEN), row.y + 9.8, 0.0, c)?;
            } else {
                s.text(kit, text, WRITTEN, left, row.y + 9.8, 0.0, width, false, c)?;
            }
        }
        if rows.bar() {
            scrollbar(s, rows.b, rows.over, rows.down)?;
        }
        s.pop_box();
        Ok(())
    }
}
