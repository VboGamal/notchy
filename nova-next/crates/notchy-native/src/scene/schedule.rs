// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Matches tab's list: every match under its day, a bell beside each, and whose are shown over it.
use super::*;

const TOP: f32 = 85.0;
const BOTTOM: f32 = 246.0;
const DAY_H: f32 = 17.0;
const ROW_H: f32 = 33.0;
const GAP: f32 = 4.0;
const WIDE: f32 = OPEN.0 - 32.0;
const SMALL: Font = font(11.0, 500);

/// A row in sight: its place in the shown ones and in the view's, how far down it is, and its day over
/// it when that is another one than the row's before.
struct Seen {
    n: usize,
    i: usize,
    y: f32,
    day: bool,
}
fn seen(v: &matches::View, at: usize) -> Vec<Seen> {
    let (mut l, mut y, mut was) = (vec![], TOP, None);
    for (n, i) in v.shown(false).into_iter().enumerate().skip(at) {
        let day = was != Some(&v.rows[i].day);
        y += if day { DAY_H } else { 0.0 };
        if y + ROW_H > BOTTOM + 0.1 {
            break;
        }
        l.push(Seen { n, i, y, day });
        was = Some(&v.rows[i].day);
        y += ROW_H + GAP;
    }
    l
}
/// The row that is first in sight when the last one is.
pub fn last_row(v: &matches::View) -> usize {
    let len = v.shown(false).len();
    (0..len).find(|at| at + seen(v, *at).len() >= len).unwrap_or(0)
}
fn row(x: f32, y: f32) -> Rect {
    Rect::new(x, y, WIDE, ROW_H)
}
pub(super) const BELL_W: f32 = 25.0;
fn bell_at(b: Rect) -> Rect {
    Rect::new(b.x + b.w - BELL_W - 5.0, b.y + (b.h - BELL_W) / 2.0, BELL_W, BELL_W)
}

fn table(kit: &Kit, x: f32) -> Rect {
    let w = kit.measure("Table", SWITCH) + 18.0;
    Rect::new(x + WIDE - w, 55.0, w, 24.0)
}
/// Whose matches can be chosen: all, one team's, or the leagues' of today; its name stands beside a
/// crest while there is room for all of them.
struct Chip<'a> {
    pick: usize,
    crest: Option<&'a str>,
    said: &'a str,
    b: Rect,
}
fn chips<'a>(kit: &Kit, x: f32, v: &'a matches::View) -> Vec<Chip<'a>> {
    let (n, others) = (v.teams.len(), v.others());
    if n < 2 && !others {
        return vec![];
    }
    let lay = |names: bool| {
        let teams = v.teams.iter().enumerate().filter(|_| n > 1).map(|(i, t)| (i + 1, Some(t.0.as_str()), if names { t.1.as_str() } else { "" }));
        let all = std::iter::once((0, None, "All")).chain(teams).chain(others.then_some((n + 1, None, "Today")));
        let mut at = x;
        all.map(|(pick, crest, said)| {
            let words = if said.is_empty() { 0.0 } else { kit.measure(said, SWITCH) + 6.0 };
            let w = words + if crest.is_some() { CREST + 10.0 } else { 14.0 };
            at += w + 5.0;
            Chip { pick, crest, said, b: Rect::new(at - w - 5.0, 55.0, w, 24.0) }
        }).collect::<Vec<_>>()
    };
    let end = if v.leagues { table(kit, x).x - 8.0 } else { x + WIDE };
    let l = lay(true);
    if l.last().is_some_and(|c| c.b.x + c.b.w <= end) { l } else { lay(false) }
}
/// All that can be pressed; a bell comes before the row it lies on.
pub(super) fn list_parts(kit: &Kit, x: f32, v: &matches::View) -> Vec<(Target, Rect)> {
    let mut l: Vec<_> = chips(kit, x, v).into_iter().map(|c| (Target::Chip(c.pick), c.b)).collect();
    if v.leagues {
        l.push((Target::Table(1), table(kit, x)));
    }
    for r in seen(v, v.at) {
        let (b, m) = (row(x, r.y), &v.rows[r.i]);
        if m.can_ring() {
            l.push((Target::RowEnd(r.n), bell_at(b)));
        }
        if m.opens {
            l.push((Target::Row(r.n), b));
        }
    }
    l
}

impl Scene {
    pub(super) fn bell_button(&self, kit: &Kit, s: &Surface, b: Rect, on: bool, h: f32) -> Result<()> {
        s.fill(s.snap_rect(b), 9.0, if on { MINT.alpha(0.16 + 0.14 * h) } else { white(0.07 + 0.1 * h) })?;
        s.icon(kit, if on { BELL } else { BELL_OFF }, b.inset((b.w - 14.0) / 2.0), S, if on { MINT } else { quiet().mix(WHITE, h) })
    }

    pub(super) fn schedule(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, t: &Touch) -> Result<()> {
        let x = r.x + 16.0;
        for c in chips(kit, x, v) {
            let (b, on, h) = (s.snap_rect(c.b), c.pick == v.pick, t.hover[Target::Chip(c.pick).index()]);
            s.fill(b, 12.0, if on { white(0.92) } else { black(0.24).mix(white(0.17), h) })?;
            let mut at = b.x + 7.0 + 3.0;
            if let Some(id) = c.crest {
                self.crest(s, id, b.x + 5.0, b.y + (b.h - CREST) / 2.0, false)?;
                at = b.x + CREST + 9.0;
            }
            s.text(kit, c.said, SWITCH, at, b.y + (b.h - kit.line(SWITCH)) / 2.0, 0.0, 1000.0, false, if on { INK } else { SOFT.mix(WHITE, h) })?;
        }
        if v.leagues {
            self.switch(kit, s, table(kit, x), "Table", t.hover[Target::Table(1).index()])?;
        }
        let rows = seen(v, v.at);
        if rows.is_empty() {
            let f = font(13.0, 500);
            return self.middle(kit, s, r, "No matches here yet", f, 160.0, quiet());
        }
        for w in &rows {
            let (o, b) = (&v.rows[w.i], s.snap_rect(row(x, w.y)));
            let m = &o.of;
            if w.day {
                let f = font(11.5, 650);
                s.text(kit, &o.day, f, x + 4.0, w.y - DAY_H + (DAY_H - kit.line(f)) / 2.0 - 1.0, 0.0, 300.0, false, if o.day == "Now" { MINT } else { SOFT })?;
            }
            if theme::moving() {
                s.fill(b, 11.0, black(0.5))?;
            }
            s.fill(b, 11.0, white(0.07 + if o.opens { 0.06 * t.hover[Target::Row(w.n).index()] } else { 0.0 }))?;
            let f = font(13.0, 500);
            let (line, top) = (b.y + (b.h - kit.line(f)) / 2.0, b.y + (b.h - CREST) / 2.0);
            let mut right = b.x + b.w - 12.0;
            if o.can_ring() {
                self.bell_button(kit, s, bell_at(b), o.bell, t.hover[Target::RowEnd(w.n).index()])?;
                right = bell_at(b).x - 10.0;
            }
            let (said, c) = match m.stage {
                Stage::Soon => (o.hour.clone(), WHITE),
                Stage::Live => (format!("{}   {}", score(m), m.clock), MINT),
                Stage::Over => (format!("{}   FT", score(m)), SOFT),
            };
            let time = Font { tabular: true, ..font(13.0, 600) };
            self.to_right(kit, s, &said, time, right, line, 0.0, c)?;
            right -= kit.measure(&said, time) + 12.0;
            let (names, left) = (format!("{} - {}", m.sides[0].name, m.sides[1].name), b.x + 10.0 + CREST + 8.0);
            let room = kit.measure(&names, f).min(right - left - CREST - 8.0);
            self.crest(s, &m.sides[0].id, b.x + 10.0, top, false)?;
            s.text(kit, &names, f, left, line, 0.0, room + 0.5, false, WHITE)?;
            self.crest(s, &m.sides[1].id, left + room + 8.0, top, false)?;
            // the league, if it fits
            let from = left + room + CREST + 20.0;
            if from + kit.measure(&m.league, SMALL) <= right {
                self.to_right(kit, s, &m.league, SMALL, right, b.y + (b.h - kit.line(SMALL)) / 2.0, 0.0, quiet())?;
            }
        }
        let (all, first) = (v.shown(false).len(), v.at.min(last_row(v)));
        let step = ROW_H + GAP;
        scrollbar(s, Rect::new(x, TOP + DAY_H, WIDE + 9.0, BOTTOM - TOP - DAY_H), (all - rows.len()) as f32 * step, first as f32 * step * (all - rows.len()) as f32 / last_row(v).max(1) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matches::{Match, Row, View};

    fn of(days: &[&str]) -> View {
        let rows = days.iter().enumerate().map(|(i, d)| Row { of: Match { id: i.to_string(), ..Default::default() }, day: d.to_string(), opens: true, ours: true, ..Default::default() }).collect();
        View { rows, leagues: true, ..Default::default() }
    }

    #[test]
    fn every_match_comes_in_sight_under_its_day() {
        let of_one = ["Today"; 9];
        for days in [&of_one[..], &["Now", "Today", "Today", "Friday", "Saturday", "Sat 9 Jan", "Sat 16 Jan"], &["Today"], &[]] {
            let v = of(days);
            let last = last_row(&v);
            assert!(last == 0 || seen(&v, last - 1).len() + last - 1 < days.len());
            let mut met = std::collections::BTreeSet::new();
            for at in 0..=last {
                let l = seen(&v, at);
                assert!(l.is_empty() || l[0].day && l[0].n == at);
                assert!(l.iter().all(|r| r.y >= TOP + DAY_H - 0.01 && r.y + ROW_H <= BOTTOM + 0.1), "{days:?}");
                assert!(l.windows(2).all(|w| w[1].day == (v.rows[w[0].i].day != v.rows[w[1].i].day)));
                met.extend(l.iter().map(|r| r.n));
            }
            assert_eq!(met.len(), days.len());
        }
        assert_eq!((seen(&of(&of_one), 0).len(), seen(&of(&["Now", "Today", "Friday", "Sunday"]), 0).len()), (4, 3));
    }

    #[test]
    fn chips_of_eight_teams_stay_clear_of_the_table() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        for n in [0, 1, 2, 3, 8] {
            let mut v = of(&["Today", "Today", "Friday"]);
            v.rows[1].ours = false;
            v.teams = (0..n).map(|i| (i.to_string(), "Borussia Monchengladbach".into())).collect();
            let l = list_parts(&kit, 0.0, &v);
            assert_eq!(l.iter().filter(|p| matches!(p.0, Target::Chip(_))).count(), if n > 1 { n + 2 } else { 2 });
            for (i, (t, b)) in l.iter().enumerate() {
                assert!(b.x >= 0.0 && b.x + b.w <= WIDE + 0.01, "{t:?}");
                assert!(l[..i].iter().all(|(o, a)| a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y || b.y + b.h <= a.y || matches!((o, t), (Target::RowEnd(_), Target::Row(_)))), "{n}: {t:?}");
                assert!(l[..i].iter().all(|(o, _)| o.index() != t.index()));
            }
        }
    }
}
