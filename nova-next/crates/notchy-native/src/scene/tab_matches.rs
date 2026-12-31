// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Matches tab: the day's games, one of them and the table.
use super::*;

/// A row of the Matches tab, and how many are in sight.
pub(super) const MATCH_ROW: f32 = 36.0;
pub const MATCH_ROWS: usize = 2;
/// The standings: the line of buttons over them, and a line of theirs.
pub(super) const TABLE_HEAD: f32 = 36.0;
pub(super) const TABLE_LINE: f32 = 30.0;
/// The Matches tab's buttons: the standings', and over these the way back, the league's name and
/// the leagues to choose from.
pub(super) fn table_parts(kit: &Kit, x: f32, v: &matches::View) -> Vec<(Target, Rect)> {
    let wide = |t: &str| kit.measure(t, SWITCH) + 18.0;
    let Some(t) = &v.table else {
        return if v.leagues { vec![(Target::Table(1), Rect::new(x + 8.0, 62.0, wide("Table"), 22.0))] } else { vec![] };
    };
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
    l.extend((0..n).map(|i| (Target::Table(3 + i), Rect::new(x + 6.0, 54.0 + TABLE_HEAD + i as f32 * TABLE_LINE, OPEN.0 - 44.0, TABLE_LINE))));
    l
}
/// What opens a match, or the opened one's two buttons.
pub(super) fn game_parts(kit: &Kit, x: f32, v: &matches::View) -> Vec<(Target, Rect, &'static str)> {
    let wide = |t: &str| kit.measure(t, SWITCH) + 18.0;
    let right = x + OPEN.0 - 40.0;
    let opens = |i: usize| v.opens.get(i) == Some(&true);
    if let Some(g) = &v.game {
        let said = if g.lineups { "Events" } else { "Lineups" };
        return vec![(Target::Game(3), Rect::new(x + 8.0, 62.0, wide("Matches"), 22.0), "Matches"), (Target::Game(4), Rect::new(right - wide(said), 62.0, wide(said), 22.0), said)];
    }
    if v.table.is_some() {
        return vec![];
    }
    let mut l = vec![];
    if opens(0) {
        let said = if v.big.stage == matches::Stage::Soon { "Teams" } else { "Events" };
        l.push((Target::Game(0), Rect::new(right - wide(said) + 6.0, 62.0, wide(said) - 6.0, 22.0), said));
    }
    l.extend((0..MATCH_ROWS).filter(|i| opens(1 + v.at + i)).map(|i| (Target::Game(1 + i), Rect::new(x + 4.0, 172.0 + i as f32 * MATCH_ROW, OPEN.0 - 40.0, MATCH_ROW - 4.0), "")));
    l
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
    /// Barcelona's match, on or coming, over the rest of the day's and the next ones.
    pub(super) fn matches(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, t: &Touch) -> Result<()> {
        let (x, w) = (r.x + 16.0, r.w - 32.0);
        let b = s.snap_rect(Rect::new(x, 54.0, w, 106.0));
        match_card(kit, s, b, 16.0)?;
        for (at, b) in table_parts(kit, x, v) {
            let h = t.hover[at.index()];
            s.fill(s.snap_rect(b), 9.0, black(0.24).mix(white(0.17), h))?;
            self.middle(kit, s, b, "Table", SWITCH, b.y + (b.h - kit.line(SWITCH)) / 2.0, SOFT.mix(WHITE, h))?;
        }
        let parts = game_parts(kit, x, v);
        for (at, b, said) in parts.iter().filter(|p| !p.2.is_empty()) {
            self.switch(kit, s, *b, said, t.hover[at.index()])?;
        }
        let m = &v.big;
        let name = font(12.5, 600);
        for (i, side) in m.sides.iter().enumerate() {
            let c = Rect::new(if i == 0 { b.x } else { b.x + b.w - 156.0 }, b.y, 156.0, b.h);
            // a name is lower than a crest, and stays clear of the buttons in the corners
            let y = b.y + if cfg!(feature = "store") { 26.0 } else { 16.0 };
            self.crest(s, &side.id, c.x + (c.w - CREST_BIG) / 2.0, y, true)?;
            let room = kit.measure(&side.name, name).min(c.w - 16.0);
            s.text(kit, &side.name, name, c.x + (c.w - room) / 2.0, b.y + 72.0, 0.0, room + 0.5, false, WHITE)?;
        }
        let (small, big) = (font(12.5, 600), Font { size: if m.stage == Stage::Soon { 22.0 } else { 36.0 }, weight: 700, ..TIME });
        // before it, the hour stands where the score will be
        let (said, under, c) = match m.stage {
            Stage::Soon if v.when.1.is_empty() => (v.when.0.clone(), "", SOFT),
            Stage::Soon => (v.when.1.clone(), v.when.0.as_str(), SOFT),
            Stage::Live => (score(m), m.clock.as_str(), MINT),
            Stage::Over => (score(m), "Full time", SOFT),
        };
        self.middle(kit, s, b, &m.league, font(10.5, 500), b.y + 14.0, quiet())?;
        self.middle(kit, s, b, &said, big, b.y + 50.0 - kit.line(big) / 2.0, WHITE)?;
        self.middle(kit, s, b, under, small, b.y + 74.0, c)?;
        if v.rows.is_empty() {
            return Ok(());
        }
        let rows = &v.rows[v.at..(v.at + MATCH_ROWS).min(v.rows.len())];
        let b = s.snap_rect(Rect::new(x, 168.0, w, 76.0));
        match_card(kit, s, b, 16.0)?;
        for (at, b, _) in parts.iter().filter(|p| p.2.is_empty()) {
            s.fill(s.snap_rect(*b), 12.0, white(0.08 * t.hover[at.index()]))?;
        }
        let f = font(13.0, 500);
        for (i, (m, when)) in rows.iter().enumerate() {
            let y = b.y + 2.0 + i as f32 * MATCH_ROW;
            if i > 0 {
                s.fill(s.snap_rect(Rect::new(b.x + 14.0, y, b.w - 28.0, 1.0)), 0.0, white(0.08))?;
            }
            let (top, line) = (y + (MATCH_ROW - CREST) / 2.0, y + (MATCH_ROW - kit.line(f)) / 2.0);
            let names = format!("{} - {}", m.sides[0].name, m.sides[1].name);
            let room = kit.measure(&names, f).min(b.w - 200.0);
            self.crest(s, &m.sides[0].id, b.x + 14.0, top, false)?;
            s.text(kit, &names, f, b.x + 41.0, line, 0.0, room + 0.5, false, WHITE)?;
            self.crest(s, &m.sides[1].id, b.x + 49.0 + room, top, false)?;
            let (said, c) = match m.stage {
                Stage::Soon => (when.clone(), SOFT),
                Stage::Live => (format!("{}   {}", score(m), m.clock), MINT),
                Stage::Over => (format!("{}   FT", score(m)), SOFT),
            };
            self.to_right(kit, s, &said, Font { tabular: true, ..f }, b.x + b.w - 14.0, line, 0.0, c)?;
        }
        let over = v.rows.len().saturating_sub(MATCH_ROWS) as f32 * MATCH_ROW;
        scrollbar(s, Rect::new(b.x, b.y + 12.0, b.w - 4.0, b.h - 24.0), over, v.at as f32 * MATCH_ROW)
    }

    pub(super) fn switch(&self, kit: &Kit, s: &Surface, b: Rect, said: &str, hover: f32) -> Result<()> {
        s.fill(s.snap_rect(b), 9.0, black(0.24).mix(white(0.17), hover))?;
        self.middle(kit, s, b, said, SWITCH, b.y + (b.h - kit.line(SWITCH)) / 2.0, SOFT.mix(WHITE, hover))
    }

    /// One match: what happened by the minute, home on the left, or the two elevens.
    pub(super) fn game(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, g: &matches::Game, t: &Touch) -> Result<()> {
        let (x, w) = (r.x + 16.0, r.w - 32.0);
        let b = s.snap_rect(Rect::new(x, 54.0, w, 190.0));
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
        let line = |i: usize, f: Font| top + i as f32 * TABLE_LINE + (TABLE_LINE - kit.line(f)) / 2.0;
        let Some(d) = &g.detail else { return self.middle(kit, s, b, "Loading", f, line(2, f), quiet()) };
        let card = |x: f32, y: f32, red: bool| s.fill(s.snap_rect(Rect::new(x, y - 5.5, 8.0, 11.0)), 2.0, if red { ALARM } else { YELLOW });
        if g.lineups {
            if d.teams.iter().all(|t| t.1.is_empty()) {
                return self.middle(kit, s, b, "No lineups yet", f, line(2, f), quiet());
            }
            s.fill(s.snap_rect(Rect::new(mid, top + 4.0, 1.0, b.h - TABLE_HEAD - 14.0)), 0.0, white(0.08))?;
            for (i, (shape, l)) in d.teams.iter().enumerate() {
                let left = b.x + 14.0 + i as f32 * (b.w / 2.0);
                s.text(kit, shape, small, left, top + 1.0, 0.0, 100.0, false, quiet())?;
                // six and five, under each other
                for (n, p) in l.iter().take(11).enumerate() {
                    let (px, y) = (left + (n / 6) as f32 * 110.0, top + 28.0 + (n % 6) as f32 * 21.5);
                    let face = font(12.0, 500);
                    s.text(kit, &p.number, Font { tabular: true, ..small }, px, y - kit.line(small) / 2.0, 0.0, 18.0, false, quiet())?;
                    let room = if p.yellow || p.red { 70.0 } else { 84.0 };
                    s.text(kit, &p.name, face, px + 19.0, y - kit.line(face) / 2.0, 0.0, room, false, WHITE)?;
                    if p.yellow || p.red {
                        card(px + 23.0 + kit.measure(&p.name, face).min(room), y, p.red)?;
                    }
                }
            }
            return Ok(());
        }
        if d.moments.is_empty() {
            return self.middle(kit, s, b, "Nothing yet", f, line(2, f), quiet());
        }
        let faint = font(11.5, 400);
        for (i, e) in d.moments.iter().skip(g.at).take(matches::LINES).enumerate() {
            let (y, home) = (top + (i as f32 + 0.5) * TABLE_LINE, e.side == 0);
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
        let over = d.moments.len().saturating_sub(matches::LINES) as f32 * TABLE_LINE;
        scrollbar(s, Rect::new(b.x, top + 6.0, b.w - 4.0, b.h - TABLE_HEAD - 16.0), over, g.at as f32 * TABLE_LINE)
    }

    /// A league's standings, or the leagues to choose from.
    pub(super) fn standings(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, table: &matches::Table, t: &Touch) -> Result<()> {
        let (x, w) = (r.x + 16.0, r.w - 32.0);
        let b = s.snap_rect(Rect::new(x, 54.0, w, 190.0));
        match_card(kit, s, b, 16.0)?;
        let parts = table_parts(kit, x, v);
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
        let line = |i: usize| top + i as f32 * TABLE_LINE;
        let text = |i: usize, f: Font| line(i) + (TABLE_LINE - kit.line(f)) / 2.0;
        let over = table.len().saturating_sub(matches::LINES) as f32 * TABLE_LINE;
        let bar = |s: &Surface| scrollbar(s, Rect::new(b.x, top + 6.0, b.w - 4.0, b.h - TABLE_HEAD - 16.0), over, table.at as f32 * TABLE_LINE);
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
            Some(l) if !l.is_empty() => &l[table.at..(table.at + matches::LINES).min(l.len())],
            none => return self.middle(kit, s, b, if none.is_some() { "No standings yet" } else { "Loading" }, f, line(2), quiet()),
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
            let own = p.id == table.team;
            if own {
                s.fill(s.snap_rect(Rect::new(b.x, y, b.w, TABLE_LINE)), 0.0, Rgba(MINT.0, MINT.1, MINT.2, 0.12))?;
            }
            let bold = Font { tabular: true, ..font(12.5, 700) };
            s.text(kit, &p.rank.to_string(), Font { weight: 600, ..bold }, b.x + 12.0, text(i, bold), 0.0, 22.0, false, if own { MINT } else { quiet() })?;
            self.crest(s, &p.id, b.x + 34.0, y + (TABLE_LINE - CREST) / 2.0, false)?;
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
