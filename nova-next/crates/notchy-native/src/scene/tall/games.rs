// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Matches in the upright panel: the day's, one of them, and a league's table.
use super::*;

/// How many of the day's rows, of a match's moments and of a table's lines are in sight.
pub const ROWS: usize = 4;
const MOMENTS: usize = 9;
const PLACES: usize = 10;
const ROW_H: f32 = 42.0;
const LINE: f32 = 28.0;
const HEAD: f32 = 122.0;

/// The first line in sight where `n` are, of a list that is scrolled as if only `least` were.
pub fn first(at: usize, len: usize, least: usize, n: usize) -> usize {
    if len <= n { 0 } else { at * (len - n) / (len - least) }
}
fn wide(kit: &Kit, t: &str) -> f32 {
    kit.measure(t, SWITCH) + 22.0
}
/// What was opened has two buttons over it.
fn game_said(g: &matches::Game) -> &'static str {
    if g.lineups { "Events" } else { "Lineups" }
}
fn big_said(v: &matches::View) -> &'static str {
    if v.big.stage == Stage::Soon { "Teams" } else { "Events" }
}

pub(super) fn parts(kit: &Kit, v: &matches::View) -> Vec<(Target, Rect)> {
    let end = |t: &str, y: f32| Rect::new(W - wide(kit, t), y, wide(kit, t), 26.0);
    if let Some(g) = &v.game {
        return vec![(Target::Game(3), Rect::new(0.0, TOP, wide(kit, "Matches"), 26.0)), (Target::Game(4), end(game_said(g), TOP))];
    }
    if let Some(t) = &v.table {
        let mut l = vec![];
        if t.back {
            l.extend([(Target::Table(0), Rect::new(0.0, TOP, W / 2.0, 28.0)), (Target::Table(1), Rect::new(W / 2.0, TOP, W / 2.0, 28.0))]);
        }
        // one league has nothing to choose from
        if t.many {
            l.push((Target::Table(2), league(kit, t)));
        }
        let n = t.choose.as_ref().map_or(0, |c| c.len()).min(matches::LINES);
        l.extend((0..n).map(|i| (Target::Table(3 + i), Rect::new(0.0, 114.0 + 44.0 * i as f32, W, 38.0))));
        return l;
    }
    let mut l = vec![];
    if v.leagues {
        l.push((Target::Table(1), Rect::new(0.0, 186.0, wide(kit, "Table"), 26.0)));
    }
    if let Some(r) = big(v) {
        if r.opens {
            l.push((Target::Game(0), end(big_said(v), 186.0)));
        }
        if r.can_ring() {
            l.push((Target::Game(1), Rect::new((W - 26.0) / 2.0, 186.0, 26.0, 26.0)));
        }
    }
    for (n, r, b) in seen(v) {
        if r.can_ring() {
            l.push((Target::RowEnd(n), bell_at(b)));
        }
        if r.opens {
            l.push((Target::Row(n), b));
        }
    }
    l
}
fn big(v: &matches::View) -> Option<&matches::Row> {
    v.big_row().map(|i| &v.rows[i])
}
/// The rows in sight, each with its place among the shown ones.
fn seen(v: &matches::View) -> Vec<(usize, &matches::Row, Rect)> {
    let all = v.shown(true);
    let from = v.at.min(all.len().saturating_sub(ROWS));
    all.into_iter().enumerate().skip(from).take(ROWS).map(|(n, i)| (n, &v.rows[i], Rect::new(0.0, 220.0 + (n - from) as f32 * (ROW_H + 4.0), W, ROW_H))).collect()
}
fn bell_at(b: Rect) -> Rect {
    Rect::new(b.x + b.w - BELL_W - 6.0, b.y + (b.h - BELL_W) / 2.0, BELL_W, BELL_W)
}
fn league(kit: &Kit, t: &matches::Table) -> Rect {
    Rect::new(0.0, 80.0, (kit.measure(t.name, LEAGUE) + if t.many { 34.0 } else { 14.0 }).min(W), 26.0)
}

impl Scene {
    pub(super) fn tall_matches(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), v: &matches::View, t: &Touch) -> Result<()> {
        if let Some(g) = &v.game {
            return self.tall_game(kit, s, (x, y), v, g, t);
        }
        if let Some(table) = &v.table {
            return self.tall_table(kit, s, (x, y), v, table, t);
        }
        let (m, b) = (&v.big, s.snap_rect(Rect::new(x, y + TOP, W, 130.0)));
        match_card(kit, s, b, 17.0)?;
        for (target, p) in parts(kit, v) {
            match target {
                Target::Row(_) => s.fill(s.snap_rect(moved(p, x, y)), 13.0, white(0.09 * t.hover[target.index()]))?,
                Target::RowEnd(_) => {}
                Target::Game(1) => self.bell_button(kit, s, moved(p, x, y), big(v).is_some_and(|r| r.bell), t.hover[target.index()])?,
                _ => self.switch(kit, s, moved(p, x, y), if target == Target::Table(1) { "Table" } else { big_said(v) }, t.hover[target.index()])?,
            }
        }
        let name = font(12.5, 600);
        for (i, side) in m.sides.iter().enumerate() {
            let c = b.x + if i == 0 { 0.0 } else { W - 78.0 };
            self.crest(s, &side.id, c + (78.0 - CREST_BIG) / 2.0, b.y + 30.0, true)?;
            self.say_mid(kit, s, &side.name, name, c + 4.0, b.y + 88.0, 70.0, WHITE)?;
        }
        let (said, under, c) = match m.stage {
            Stage::Soon if v.when.1.is_empty() => (v.when.0.clone(), "", SOFT),
            Stage::Soon => (v.when.1.clone(), v.when.0.as_str(), SOFT),
            Stage::Live => (score(m), m.clock.as_str(), MINT),
            Stage::Over => (score(m), "Full time", SOFT),
        };
        let big = Font { size: if m.stage == Stage::Soon { 13.0 } else { 26.0 }, weight: 700, ..TIME };
        self.middle(kit, s, b, &m.league, font(11.0, 500), b.y + 10.0, quiet())?;
        self.middle(kit, s, b, &said, big, b.y + 54.0 - kit.line(big) / 2.0, WHITE)?;
        self.middle(kit, s, b, under, font(12.0, 600), b.y + 106.0, c)?;
        for (place, r, b) in seen(v) {
            let (m, b) = (&r.of, s.snap_rect(moved(b, x, y)));
            s.fill(b, 13.0, white(0.07))?;
            let mut end = b.x + b.w - 11.0;
            if r.can_ring() {
                self.bell_button(kit, s, bell_at(b), r.bell, t.hover[Target::RowEnd(place).index()])?;
                end = bell_at(b).x - 7.0;
            }
            // the day over the hour
            let (a, z) = match m.stage {
                Stage::Soon => (r.day.clone(), r.hour.clone()),
                Stage::Live => (m.sides[0].score.to_string(), m.sides[1].score.to_string()),
                Stage::Over => (m.sides[0].score.to_string(), m.sides[1].score.to_string()),
            };
            let f = Font { tabular: true, ..font(12.0, 600) };
            let c = match m.stage { Stage::Soon => SOFT, Stage::Live => MINT, Stage::Over => WHITE };
            let room = kit.measure(&a, f).max(kit.measure(&z, f));
            for (n, said) in [a, z].iter().enumerate() {
                let mid = b.y + 11.5 + 19.0 * n as f32;
                self.crest(s, &m.sides[n].id, b.x + 9.0, mid - CREST / 2.0, false)?;
                self.say(kit, s, &m.sides[n].name, name, b.x + 34.0, mid - kit.line(name) / 2.0, end - b.x - 34.0 - 8.0 - room, WHITE)?;
                self.to_right(kit, s, said, f, end, mid - kit.line(f) / 2.0, 0.0, c)?;
            }
        }
        Ok(())
    }

    fn tall_game(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), v: &matches::View, g: &matches::Game, t: &Touch) -> Result<()> {
        for ((target, b), said) in parts(kit, v).into_iter().zip(["Matches", game_said(g)]) {
            self.switch(kit, s, moved(b, x, y), said, t.hover[target.index()])?;
        }
        let (m, b) = (&g.of, s.snap_rect(Rect::new(x, y + 82.0, W, END - 82.0)));
        match_card(kit, s, b, 17.0)?;
        let (total, small, f) = (Font { size: 18.0, weight: 700, ..TIME }, font(11.0, 500), font(12.5, 600));
        let said = if m.stage == Stage::Soon { "vs".into() } else { score(m) };
        let (mid, half, line) = (b.x + W / 2.0, kit.measure(&said, total) / 2.0, b.y + 18.0);
        self.middle(kit, s, b, &said, total, line - kit.line(total) / 2.0, WHITE)?;
        self.crest(s, &m.sides[0].id, mid - half - 10.0 - CREST, line - CREST / 2.0, false)?;
        self.crest(s, &m.sides[1].id, mid + half + 10.0, line - CREST / 2.0, false)?;
        let clock = match m.stage { Stage::Live => m.clock.as_str(), Stage::Over => "FT", _ => "" };
        self.to_right(kit, s, clock, small, b.x + W - 12.0, line - kit.line(small) / 2.0, 0.0, if m.stage == Stage::Live { MINT } else { quiet() })?;
        let nothing = |t: &str| self.middle(kit, s, b, t, f, b.y + b.h / 2.0, quiet());
        let Some(d) = &g.detail else { return nothing("Loading") };
        let card = |x: f32, y: f32, red: bool| s.fill(s.snap_rect(Rect::new(x, y - 5.5, 8.0, 11.0)), 2.0, if red { ALARM } else { YELLOW });
        let top = b.y + 36.0;
        if g.lineups {
            if d.teams.iter().all(|t| t.1.is_empty()) {
                return nothing("No lineups yet");
            }
            s.fill(s.snap_rect(Rect::new(mid, top + 4.0, 1.0, b.h - 50.0)), 0.0, white(0.08))?;
            for (i, (shape, l)) in d.teams.iter().enumerate() {
                let left = b.x + 8.0 + i as f32 * W / 2.0;
                s.text(kit, shape, small, left, top + 1.0, 0.0, 90.0, false, quiet())?;
                for (n, p) in l.iter().take(11).enumerate() {
                    let (y, face) = (top + 31.0 + n as f32 * 23.0, font(12.0, 500));
                    s.text(kit, &p.number, Font { tabular: true, ..small }, left, y - kit.line(small) / 2.0, 0.0, 16.0, false, quiet())?;
                    let room = if p.yellow || p.red { 62.0 } else { 76.0 };
                    self.say(kit, s, &p.name, face, left + 17.0, y - kit.line(face) / 2.0, room, WHITE)?;
                    if p.yellow || p.red {
                        card(left + 20.0 + kit.measure(&p.name, face).min(room), y, p.red)?;
                    }
                }
            }
            return Ok(());
        }
        if d.moments.is_empty() {
            return nothing("Nothing yet");
        }
        let (from, faint) = (first(g.at, d.moments.len(), matches::LINES, MOMENTS), font(11.0, 400));
        for (i, e) in d.moments.iter().skip(from).take(MOMENTS).enumerate() {
            let y = top + 16.0 + 30.0 * i as f32;
            let minute = Font { tabular: true, ..font(12.0, 600) };
            self.to_right(kit, s, &e.at, minute, b.x + 36.0, y - kit.line(minute) / 2.0, 0.0, MINT)?;
            let icon = Rect::new(b.x + 44.0, y - 7.0, 14.0, 14.0);
            match e.what {
                matches::What::Goal => s.icon(kit, BALL, icon, S, WHITE)?,
                matches::What::Change => s.icon(kit, SWAP, icon, S, GREEN)?,
                w => card(icon.x + 3.0, y, w == matches::What::Red)?,
            }
            // whose it is, at the end
            self.crest(s, &m.sides[e.side.min(1)].id, b.x + W - 14.0 - CREST, y - CREST / 2.0, false)?;
            let room = W - 66.0 - 40.0;
            let up = if e.with.is_empty() { 0.0 } else { 6.5 };
            self.say(kit, s, &e.who, f, b.x + 66.0, y - up - kit.line(f) / 2.0, room, WHITE)?;
            self.say(kit, s, &e.with, faint, b.x + 66.0, y + 7.0 - kit.line(faint) / 2.0, room, quiet())?;
        }
        scrollbar(s, Rect::new(b.x, top + 4.0, W - 3.0, b.h - 48.0), d.moments.len().saturating_sub(MOMENTS) as f32 * 30.0, from as f32 * 30.0)
    }

    fn tall_table(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), v: &matches::View, table: &matches::Table, t: &Touch) -> Result<()> {
        let (f, small) = (font(12.5, 500), font(11.0, 500));
        for (target, b) in parts(kit, v) {
            let (b, h) = (s.snap_rect(moved(b, x, y)), t.hover[target.index()]);
            match target {
                Target::Table(i @ (0 | 1)) => {
                    let ends = Rect { x: b.x - if i == 1 { 14.0 } else { 0.0 }, w: b.w + 14.0, ..b };
                    s.push_box(b);
                    s.fill(ends, 10.0, black(0.24))?;
                    s.pop_box();
                    if i == 1 {
                        s.fill(b.inset(2.0), 8.0, white(0.17))?;
                    }
                    self.middle(kit, s, b, ["Matches", "Table"][i], SWITCH, b.y + 14.0 - kit.line(SWITCH) / 2.0, if i == 1 { WHITE } else { SOFT.mix(WHITE, h) })?;
                }
                Target::Table(2) => s.fill(b, 9.0, white(0.07 + 0.08 * h))?,
                Target::Table(i) => {
                    let Some(name) = table.choose.as_ref().and_then(|l| l.get(table.at + i - 3)) else { continue };
                    s.fill(b, 12.0, white(0.07 + 0.08 * h))?;
                    s.text(kit, name, f, b.x + 12.0, b.y + 19.0 - kit.line(f) / 2.0, 0.0, W - 24.0, false, if *name == table.name { MINT } else { WHITE })?;
                }
                _ => {}
            }
        }
        let l = moved(league(kit, table), x, y);
        s.text(kit, table.name, LEAGUE, l.x + if table.many { 9.0 } else { 0.0 }, l.y + 13.0 - kit.line(LEAGUE) / 2.0, 0.0, W, false, WHITE)?;
        if table.many {
            s.icon(kit, CHEVRON, Rect::new(l.x + l.w - 21.0, l.y + 6.5, 13.0, 13.0), S, SOFT)?;
        }
        if table.choose.is_some() {
            return scrollbar(s, Rect::new(x, y + 114.0, W + 7.0, 214.0), table.len().saturating_sub(matches::LINES) as f32 * 44.0, table.at as f32 * 44.0);
        }
        // the played, the difference and the points: there is no room for more
        let column = |i: usize| Rect::new(x + W - 88.0 + [0.0, 26.0, 58.0][i], 0.0, [24.0, 30.0, 28.0][i], 0.0);
        for (i, name) in ["P", "GD", "Pts"].into_iter().enumerate() {
            self.middle(kit, s, column(i), name, small, y + 107.0, quiet())?;
        }
        let lines = match &table.lines {
            Some(l) if !l.is_empty() => l,
            none => return self.say_mid(kit, s, if none.is_some() { "No standings yet" } else { "Loading" }, f, x, y + 220.0, W, quiet()),
        };
        let from = first(table.at, lines.len(), matches::LINES, PLACES);
        for (i, l) in lines.iter().skip(from).take(PLACES).enumerate() {
            let b = s.snap_rect(Rect::new(x, y + HEAD + LINE * i as f32, W, LINE));
            let mid = |f: Font| b.y + b.h / 2.0 - kit.line(f) / 2.0;
            let p = match l {
                matches::Line::Group(name) => {
                    s.text(kit, name, small, b.x + 6.0, mid(small), 0.0, 120.0, false, SOFT)?;
                    continue;
                }
                matches::Line::Place(p) => p,
            };
            let own = table.teams.contains(&p.id);
            if own {
                s.fill(b, 9.0, MINT.alpha(0.14))?;
            }
            let bold = Font { tabular: true, ..font(12.5, 700) };
            self.to_right(kit, s, &p.rank.to_string(), Font { weight: 600, ..bold }, b.x + 19.0, mid(bold), 0.0, if own { MINT } else { quiet() })?;
            self.crest(s, &p.id, b.x + 25.0, b.y + (b.h - CREST) / 2.0, false)?;
            self.say(kit, s, &p.name, f, b.x + 49.0, mid(f), W - 88.0 - 52.0, WHITE)?;
            for (n, at) in [0, 4, 5].into_iter().enumerate() {
                let (font, c) = if n == 2 { (bold, if own { MINT } else { WHITE }) } else { (Font { tabular: true, ..f }, SOFT) };
                self.middle(kit, s, column(n), &p.of[at], font, mid(font), c)?;
            }
        }
        scrollbar(s, Rect::new(x, y + HEAD, W + 7.0, END - HEAD), lines.len().saturating_sub(PLACES) as f32 * LINE, from as f32 * LINE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_comes_in_sight() {
        for len in [3, 9, 11, 20, 36] {
            let last = usize::saturating_sub(len, 5);
            let at: Vec<_> = (0..=last).map(|at| first(at, len, 5, 10)).collect();
            assert!(at[0] == 0 && at[at.len() - 1] == usize::saturating_sub(len, 10) && at.windows(2).all(|w| w[1] - w[0] <= 1), "{len}: {at:?}");
            // the team, last of the five that would be in sight, is among the ten
            assert!((0..=last).all(|i| first(i, len, 5, 10) <= i && first(i, len, 5, 10) + 10 > (i + 4).min(len - 1)));
        }
    }
}