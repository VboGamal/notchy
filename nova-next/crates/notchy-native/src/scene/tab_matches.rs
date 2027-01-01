// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Matches tab: the day's games, one of them and the table.
use super::{tall::first, *};

/// The line of buttons over the standings.
const TABLE_HEAD: f32 = 36.0;
/// How many lines of theirs, or of a match's moments, an island `high` shows, and how high one is.
fn lines_in(high: f32) -> (usize, f32) {
    let n = ((high - 110.0) / 30.0) as usize;
    (n, (high - 110.0) / n as f32)
}
/// The Matches tab's buttons: the standings', and over these the way back, the league's name and
/// the leagues to choose from.
pub(super) fn table_parts(kit: &Kit, x: f32, v: &matches::View, high: f32) -> Vec<(Target, Rect)> {
    let wide = |t: &str| kit.measure(t, SWITCH) + 18.0;
    let Some(t) = &v.table else { return vec![] };
    let (mut l, mut at) = (vec![], x + 10.0);
    if t.back {
        for (i, name) in ["Matches", "Table"].into_iter().enumerate() {
            l.push((Target::Table(i), Rect::new(at, 61.0, wide(name), 22.0)));
            at += wide(name);
        }
        at += 6.0;
    }
    l.push((Target::Table(2), Rect::new(at, 61.0, kit.measure(t.name, LEAGUE) + if t.many { 30.0 } else { 14.0 }, 22.0)));
    let n = t.choose.as_ref().map_or(0, |c| c.len()).min(matches::LINES);
    let line = lines_in(high).1;
    l.extend((0..n).map(|i| (Target::Table(3 + i), Rect::new(x + 6.0, 54.0 + TABLE_HEAD + i as f32 * line, OPEN.0 - 44.0, line))));
    l
}
/// The opened match's two buttons.
pub(super) fn game_parts(kit: &Kit, x: f32, v: &matches::View) -> Vec<(Target, Rect, &'static str)> {
    let wide = |t: &str| kit.measure(t, SWITCH) + 18.0;
    let right = x + OPEN.0 - 40.0;
    let Some(g) = &v.game else { return vec![] };
    let said = if g.lineups { "Events" } else { "Lineups" };
    vec![(Target::Game(3), Rect::new(x + 8.0, 62.0, wide("Matches"), 22.0), "Matches"), (Target::Game(4), Rect::new(right - wide(said), 62.0, wide(said), 22.0), said)]
}
pub(super) const SWITCH: Font = font(11.5, 600);
pub(super) const LEAGUE: Font = font(12.5, 600);
/// The Matches tab's card. Its words are small: over a moving theme they get a darker ground.
pub(super) fn match_card(kit: &Kit, s: &Surface, b: Rect, r: f32) -> Result<()> {
    if theme::moving() {
        s.fill(b, r, black(0.5))?;
    }
    panel(kit, s, b, r)
}
pub(super) fn score(m: &matches::Match) -> String {
    format!("{} - {}", m.sides[0].score, m.sides[1].score)
}

impl Scene {
    pub(super) fn switch(&self, kit: &Kit, s: &Surface, b: Rect, said: &str, hover: f32) -> Result<()> {
        s.fill(s.snap_rect(b), 9.0, black(0.24).mix(white(0.17), hover))?;
        self.middle(kit, s, b, said, SWITCH, b.y + (b.h - kit.line(SWITCH)) / 2.0, SOFT.mix(WHITE, hover))
    }

    /// One match: what happened by the minute, home on the left, or the two elevens.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn game(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, g: &matches::Game, t: &Touch, high: f32) -> Result<()> {
        let (x, w, (n, tall)) = (r.x + 16.0, r.w - 32.0, lines_in(high));
        let b = s.snap_rect(Rect::new(x, 54.0, w, high - 70.0));
        match_card(kit, s, b, 16.0)?;
        for (at, b, said) in game_parts(kit, x, v) {
            self.switch(kit, s, b, said, t.hover[at.index()])?;
        }
        let (m, mid, top) = (&g.of, b.x + b.w / 2.0, b.y + TABLE_HEAD);
        let total = Font { size: 16.0, weight: 700, ..TIME };
        let small = font(11.0, 500);
        let said = if m.stage == matches::Stage::Soon { "vs".into() } else { score(m) };
        let half = kit.measure(&said, total) / 2.0;
        let clock = match m.stage { matches::Stage::Live => m.clock.as_str(), matches::Stage::Over => "FT", _ => "" };
        self.middle(kit, s, b, &said, total, b.y + 19.0 - kit.line(total) / 2.0, WHITE)?;
        self.crest(s, &m.sides[0].id, mid - half - 10.0 - CREST, b.y + 9.5, false)?;
        self.crest(s, &m.sides[1].id, mid + half + 10.0, b.y + 9.5, false)?;
        s.text(kit, clock, small, mid + half + 38.0, b.y + 19.0 - kit.line(small) / 2.0, 0.0, 100.0, false, if m.stage == matches::Stage::Live { MINT } else { quiet() })?;
        let f = font(12.5, 600);
        let line = |i: usize, f: Font| top + i as f32 * tall + (tall - kit.line(f)) / 2.0;
        let Some(d) = &g.detail else { return self.middle(kit, s, b, "Loading", f, line(n / 2, f), quiet()) };
        let card = |x: f32, y: f32, red: bool| s.fill(s.snap_rect(Rect::new(x, y - 5.5, 8.0, 11.0)), 2.0, if red { ALARM } else { YELLOW });
        if g.lineups {
            if d.teams.iter().all(|t| t.1.is_empty()) {
                return self.middle(kit, s, b, "No lineups yet", f, line(n / 2, f), quiet());
            }
            return self.pitch(kit, s, Rect::new(b.x + 5.0, top - 1.0, b.w - 10.0, b.h - TABLE_HEAD - 4.0), m, d);
        }
        if d.moments.is_empty() {
            return self.middle(kit, s, b, "Nothing yet", f, line(n / 2, f), quiet());
        }
        let faint = font(11.5, 400);
        for (i, e) in d.moments.iter().skip(first(g.at, d.moments.len(), matches::LINES, n)).take(n).enumerate() {
            let (y, home) = (top + (i as f32 + 0.5) * tall, e.side == 0);
            let minute = Font { tabular: true, ..font(12.0, 600) };
            self.middle(kit, s, b, &e.at, minute, line(i, minute), MINT)?;
            // away from the minute: the sign, the name, the other name
            let icon = Rect::new(if home { mid - 48.0 } else { mid + 34.0 }, y - 7.0, 14.0, 14.0);
            match e.what {
                matches::What::Goal => s.icon(kit, BALL, icon, S, WHITE)?,
                matches::What::Change => s.icon(kit, SWAP, icon, S, GREEN)?,
                w => card(icon.x + 3.0, y, w == matches::What::Red)?,
            }
            let who = kit.measure(&e.who, f).min(150.0);
            let with = kit.measure(&e.with, faint).min(172.0 - who - 8.0);
            let (a, z) = if home { (mid - 58.0 - who, mid - 66.0 - who - with) } else { (mid + 58.0, mid + 66.0 + who) };
            s.text(kit, &e.who, f, a, line(i, f), 0.0, who + 0.5, false, WHITE)?;
            if with > 20.0 {
                s.text(kit, &e.with, faint, z, line(i, faint), 0.0, with + 0.5, false, quiet())?;
            }
        }
        let from = first(g.at, d.moments.len(), matches::LINES, n);
        scrollbar(s, Rect::new(b.x, top + 6.0, b.w - 4.0, b.h - TABLE_HEAD - 16.0), d.moments.len().saturating_sub(n) as f32 * tall, from as f32 * tall)
    }

    /// A league's standings, or the leagues to choose from.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn standings(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, table: &matches::Table, t: &Touch, high: f32) -> Result<()> {
        let (x, w, (n, tall)) = (r.x + 16.0, r.w - 32.0, lines_in(high));
        let b = s.snap_rect(Rect::new(x, 54.0, w, high - 70.0));
        match_card(kit, s, b, 16.0)?;
        let parts = table_parts(kit, x, v, high);
        let part = |i: usize| parts.iter().find(|p| p.0 == Target::Table(i)).map(|p| p.1);
        let hover = |i: usize| t.hover[Target::Table(i).index()];
        if let (Some(a), Some(z)) = (part(0), part(1)) {
            s.fill(s.snap_rect(Rect { w: a.w + z.w, ..a }.inset(-2.0)), 10.0, black(0.24))?;
            s.fill(s.snap_rect(z), 8.0, white(0.17))?;
            for (i, (name, b)) in [("Matches", a), ("Table", z)].into_iter().enumerate() {
                self.middle(kit, s, b, name, SWITCH, b.y + (b.h - kit.line(SWITCH)) / 2.0, if i == 1 { WHITE } else { SOFT.mix(WHITE, hover(0)) })?;
            }
        }
        if let Some(l) = part(2) {
            s.fill(s.snap_rect(l), 8.0, white(0.1 * if table.many { hover(2) } else { 0.0 }))?;
            s.text(kit, table.name, LEAGUE, l.x + 7.0, l.y + (l.h - kit.line(LEAGUE)) / 2.0, 0.0, l.w, false, WHITE)?;
            if table.many {
                s.icon(kit, CHEVRON, Rect::new(l.x + l.w - 20.0, l.y + 4.5, 13.0, 13.0), S, SOFT)?;
            }
        }
        let (f, top) = (font(12.5, 500), b.y + TABLE_HEAD);
        let line = |i: usize| top + i as f32 * tall;
        let text = |i: usize, f: Font| line(i) + (tall - kit.line(f)) / 2.0;
        // (the leagues to choose from are always as many as their buttons)
        let (n, from) = if table.choose.is_some() { (matches::LINES, table.at) } else { (n, first(table.at, table.len(), matches::LINES, n)) };
        let bar = |s: &Surface| scrollbar(s, Rect::new(b.x, top + 6.0, b.w - 4.0, b.h - TABLE_HEAD - 16.0), table.len().saturating_sub(n) as f32 * tall, from as f32 * tall);
        if let Some(l) = &table.choose {
            for (i, name) in l.iter().skip(table.at).take(matches::LINES).enumerate() {
                let row = part(3 + i).unwrap_or_default();
                s.fill(s.snap_rect(row), 9.0, white(0.08 * hover(3 + i)))?;
                s.text(kit, name, f, row.x + 10.0, text(i, f), 0.0, row.w - 20.0, false, if *name == table.name { MINT } else { WHITE })?;
            }
            return bar(s);
        }
        // each number stands in the middle of its column
        let right = b.x + b.w - 12.0;
        let column = |i: usize| if i == 5 { Rect::new(right - 34.0, 0.0, 34.0, 0.0) } else { Rect::new(right - 34.0 - 30.0 * (5 - i) as f32, 0.0, 30.0, 0.0) };
        let small = font(11.0, 500);
        for (i, name) in ["P", "W", "D", "L", "GD", "Pts"].into_iter().enumerate() {
            self.middle(kit, s, column(i), name, small, b.y + (TABLE_HEAD - kit.line(small)) / 2.0, quiet())?;
        }
        let lines = match &table.lines {
            Some(l) if !l.is_empty() => &l[from..(from + n).min(l.len())],
            none => return self.middle(kit, s, b, if none.is_some() { "No standings yet" } else { "Loading" }, f, line(n / 2), quiet()),
        };
        s.push_clip(kit, b, 16.0)?;
        for (i, l) in lines.iter().enumerate() {
            let y = line(i);
            s.fill(s.snap_rect(Rect::new(b.x, y, b.w, 1.0)), 0.0, white(0.08))?;
            let p = match l {
                matches::Line::Group(name) => {
                    s.text(kit, name, small, b.x + 12.0, text(i, small), 0.0, 200.0, false, SOFT)?;
                    continue;
                }
                matches::Line::Place(p) => p,
            };
            let own = table.teams.contains(&p.id);
            if own {
                s.fill(s.snap_rect(Rect::new(b.x, y, b.w, tall)), 0.0, Rgba(MINT.0, MINT.1, MINT.2, 0.12))?;
            }
            let bold = Font { tabular: true, ..font(12.5, 700) };
            s.text(kit, &p.rank.to_string(), Font { weight: 600, ..bold }, b.x + 12.0, text(i, bold), 0.0, 22.0, false, if own { MINT } else { quiet() })?;
            self.crest(s, &p.id, b.x + 34.0, y + (tall - CREST) / 2.0, false)?;
            s.text(kit, &p.name, f, b.x + 61.0, text(i, f), 0.0, column(0).x - b.x - 66.0, false, WHITE)?;
            for (n, v) in p.of.iter().enumerate() {
                let (font, c) = if n == 5 { (bold, if own { MINT } else { WHITE }) } else { (Font { tabular: true, ..f }, SOFT) };
                self.middle(kit, s, column(n), v, font, text(i, font), c)?;
            }
        }
        s.pop();
        bar(s)
    }
}
