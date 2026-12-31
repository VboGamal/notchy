// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Notes and the clipboard in the upright panel: four rows, each with as much of its text as it holds.
use super::*;

const GAP: f32 = 8.0;
const TEXT: Font = font(13.0, 400);
const LINE: f32 = 17.0;
const WRITE_AT: Rect = Rect::new(0.0, TOP, W, 40.0);
/// The whole clip's text.
const WHOLE_AT: Rect = Rect::new(0.0, 86.0, W, END - 86.0);
const WHOLE_W: f32 = W - 8.0 - BAR;
/// What came while one focused: one line, or the open list.
const MISSED: Rect = Rect::new(0.0, TOP, W, 38.0);
const MISSED_ALL: Rect = Rect::new(0.0, TOP, W, END - TOP);

/// The line that is written in, as letter_at() and write() have it: from the open island's left.
pub fn line_for(f: &Facts, note: bool) -> Line {
    let x = (WIN_W - SIZE.0) / 2.0 + beside(f) + 12.0 - (WIN_W - OPEN.0) / 2.0;
    Line { x, room: W - 24.0, ..if note { WRITE } else { DAY } }
}
/// How much longer a whole clip is than its box.
pub fn whole_over(kit: &Kit, text: &str) -> f32 {
    (kit.lines(text, WHOLE_TEXT, WHOLE_W) as f32 * WHOLE_LINE + 4.0 - WHOLE_AT.h).max(0.0)
}
/// Where the list starts, and how many rows are in sight.
fn space(clips: bool, v: &lists::View) -> (f32, usize) {
    if !clips { (96.0, 4) } else if v.missed.is_empty() { (86.0, 4) } else { (132.0, 3) }
}
/// How many rows are in sight.
pub fn rows(clips: bool, v: &lists::View) -> usize {
    space(clips, v).1
}
/// The rows in sight, each with its place in the list.
fn shown(clips: bool, v: &lists::View) -> Vec<(usize, Rect)> {
    let ((top, n), len) = (space(clips, v), if clips { v.clips.len() } else { v.notes.len() });
    let h = (END - top - GAP * (n - 1) as f32) / n as f32;
    let from = v.scroll[clips as usize].min(len.saturating_sub(n));
    let w = if len > n { W - BAR - 4.0 } else { W };
    (from..len.min(from + n)).map(|i| (i, Rect::new(0.0, top + (i - from) as f32 * (h + GAP), w, h))).collect()
}
fn row_end(b: Rect, clips: bool) -> Rect {
    if clips { Rect::new(b.x + b.w - 32.0, b.y + 6.0, 26.0, 26.0) } else { Rect::new(b.x + b.w - 34.0, b.y + (b.h - 28.0) / 2.0, 28.0, 28.0) }
}
fn row_whole(b: Rect) -> Rect {
    Rect::new(b.x + b.w - 32.0, b.y + b.h - 32.0, 26.0, 26.0)
}
fn phone(kit: &Kit, down: f32) -> Rect {
    Rect::new(0.0, TOP + down, kit.measure(BOTH_WAYS, PHONE_FONT) + 39.0, 28.0)
}

pub(super) fn parts(kit: &Kit, clips: bool, v: &lists::View) -> Vec<(Target, Rect)> {
    if clips && v.full.is_some() {
        return [(Target::Back, 0.0), (Target::FullPin, W - 62.0), (Target::FullCopy, W - 30.0)].map(|(t, x)| (t, Rect::new(x, TOP, 30.0, 30.0))).into();
    }
    let (mut l, mut down) = (vec![], 0.0);
    if clips && !v.missed.is_empty() {
        l.push((Target::MissedClear, Rect::new(W - 34.0, TOP + 4.0, 30.0, 30.0)));
        if v.missed_open {
            l.push((Target::Missed, MISSED_ALL));
            return l;
        }
        l.push((Target::Missed, MISSED));
        down = 46.0;
    }
    if clips {
        l.extend([(Target::Clear, Rect::new(W - 30.0, TOP - 1.0 + down, 30.0, 30.0)), (Target::Phone, phone(kit, down))]);
    } else {
        l.push((Target::Write, WRITE_AT));
    }
    for (i, b) in shown(clips, v) {
        l.push((Target::RowEnd(i), row_end(b, clips)));
        if clips && v.clips[i].long {
            l.push((Target::RowWhole(i), row_whole(b)));
        }
        l.push((Target::Row(i), b));
    }
    l
}

impl Scene {
    pub(super) fn tall_lists(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), f: &Facts, t: &Touch) -> Result<()> {
        let (v, clips) = (&f.lists, f.tab == 6);
        let hover = |t_: Target| t.hover[t_.index()];
        let ink = |t_: Target| SOFT.mix(WHITE, hover(t_));
        let all = parts(kit, clips, v);
        let part = |t_: Target| all.iter().find(|p| p.0 == t_).map_or(Rect::default(), |p| moved(p.1, x, y));
        if let Some(full) = v.full.as_ref().filter(|_| clips) {
            let on = v.clips.get(full.at).is_some_and(|c| c.pinned);
            button(kit, s, part(Target::Back), BACK, 17.0, ink(Target::Back), hover(Target::Back))?;
            s.text(kit, &format!("{} characters", thousands(full.chars)), font(12.0, 400), x + 36.0, y + 55.0, 0.0, 110.0, false, DIM)?;
            button(kit, s, part(Target::FullPin), PIN, 17.0, if on { MINT } else { ink(Target::FullPin) }, hover(Target::FullPin))?;
            button(kit, s, part(Target::FullCopy), COPIES, 17.0, if full.copied { GREEN } else { ink(Target::FullCopy) }, hover(Target::FullCopy))?;
            let (b, over) = (moved(WHOLE_AT, x, y), whole_over(kit, &full.text));
            s.push_box(b);
            s.text(kit, &full.text, WHOLE_TEXT, b.x + 2.0, b.y + 2.0 - full.scroll.min(over), WHOLE_LINE, WHOLE_W, true, WHITE)?;
            scrollbar(s, b, over, full.scroll.min(over))?;
            s.pop_box();
            return Ok(());
        }
        if clips && !v.missed.is_empty() {
            let (open, name) = (v.missed_open, font(13.5, 600));
            let b = s.snap_rect(part(Target::Missed));
            s.fill(b, 13.0, MINT.alpha(0.09))?;
            s.ring(kit, b, 13.0, b.inset(1.0), 12.0, MINT.alpha(0.22))?;
            button(kit, s, part(Target::MissedClear), CROSS, 12.0, ink(Target::MissedClear), hover(Target::MissedClear))?;
            if open {
                s.text(kit, "While you focused", font(12.5, 500), b.x + 12.0, b.y + 11.0, 0.0, 160.0, false, SOFT)?;
                for (i, (app, words)) in v.missed.iter().skip(v.missed_at).take(6).enumerate() {
                    let at = b.y + 44.0 + 50.0 * i as f32;
                    self.say(kit, s, app, name, b.x + 12.0, at, W - 24.0, WHITE)?;
                    self.say(kit, s, words, TEXT, b.x + 12.0, at + 18.0, W - 24.0, SOFT)?;
                }
                return Ok(());
            }
            let (n, (app, words)) = (v.missed.len().to_string(), &v.missed[0]);
            let (mut at, line) = (b.x + 12.0, b.y + 19.0 - kit.line(name) / 2.0);
            for (t, c) in [(&n, MINT), (app, WHITE)] {
                let room = kit.measure(t, name).min(90.0);
                self.say(kit, s, t, name, at, line, room + 0.5, c)?;
                at += room + 7.0;
            }
            self.say(kit, s, words, TEXT, at, line, (b.x + W - 38.0 - at).max(10.0), SOFT)?;
        }
        if clips {
            button(kit, s, part(Target::Clear), CROSS, 17.0, ink(Target::Clear), hover(Target::Clear))?;
            let b = part(Target::Phone);
            s.fill(s.snap_rect(b), 11.0, MINT.alpha(0.15 + 0.12 * hover(Target::Phone)))?;
            s.icon(kit, PHONE, Rect::new(b.x + 10.0, b.y + 7.5, 13.0, 13.0), S, MINT)?;
            s.text(kit, BOTH_WAYS, PHONE_FONT, b.x + 29.0, b.y + (b.h - kit.line(PHONE_FONT)) / 2.0, 0.0, 1000.0, false, MINT)?;
        } else {
            let (b, l) = (part(Target::Write), line_for(f, true));
            panel(kit, s, s.snap_rect(b), 13.0)?;
            self.write(kit, s, &l, Rect::new(x + 12.0 - l.x, y, 0.0, 0.0), b.y + 10.8, &v.write, v.typing, v.caret)?;
        }
        let (seen, (top, n)) = (shown(clips, v), space(clips, v));
        if seen.is_empty() {
            return self.say_mid(kit, s, if clips { "Copied text shows up here" } else { "Your notes show up here" }, TEXT, x, y + 220.0, W, DIM);
        }
        for (i, b) in &seen {
            let (i, row) = (*i, moved(*b, x, y));
            let over = hover(Target::Row(i)).max(hover(Target::RowEnd(i))).max(hover(Target::RowWhole(i)));
            let b = s.snap_rect(row);
            s.fill(b, 13.0, white(0.07 + 0.05 * over))?;
            s.ring(kit, b, 13.0, b.inset(1.0), 12.0, white(0.10))?;
            let (end, h) = (row_end(row, clips), hover(Target::RowEnd(i)));
            let (text, c) = if clips {
                let c = &v.clips[i];
                // a file is opened, not pinned
                let file = c.phone.is_some_and(|k| k != Kind::Text);
                button(kit, s, end, if file { OPEN_IT } else { PIN }, 13.0, if c.pinned { MINT } else { SOFT.mix(WHITE, h).alpha(0.55 + 0.45 * over) }, h)?;
                if let Some(k) = c.phone {
                    s.icon(kit, kind_icon(k), Rect::new(end.x + 6.0, row.y + row.h / 2.0 - 7.0, 14.0, 14.0), S, MINT)?;
                }
                if c.long && over > 0.0 {
                    let h = hover(Target::RowWhole(i));
                    button(kit, s, row_whole(row), WHOLE, 12.0, SOFT.mix(WHITE, h).alpha(over), h)?;
                }
                (&c.text, WHITE)
            } else {
                button(kit, s, end, CROSS, 14.0, SOFT.mix(WHITE, h).alpha(0.55 + 0.45 * over), h)?;
                (&v.notes[i], if v.copied.contains(&i) { GOOD } else { WHITE })
            };
            let (room, most) = (row.w - 12.0 - 38.0, ((row.h - 14.0) / LINE) as u32);
            // (only so much of a long one is ever seen)
            let some: String = text.chars().take(400).collect();
            let said = kit.cut(&some, TEXT, room, most);
            let lines = kit.lines(&said, TEXT, room) as f32;
            s.text(kit, &said, TEXT, row.x + 12.0, row.y + (row.h - lines * LINE) / 2.0, LINE, room, true, c)?;
        }
        let len = if clips { v.clips.len() } else { v.notes.len() };
        let step = (END - top + GAP) / n as f32;
        scrollbar(s, Rect::new(x, y + top, W, END - top), len.saturating_sub(n) as f32 * step, seen[0].0 as f32 * step)
    }
}