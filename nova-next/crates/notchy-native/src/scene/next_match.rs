// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Matches tab between the two pieces: the next match big, the ones after it on small cards, and
//! whose are shown beside the tab's name. The island is taller for it.
use super::*;

/// How high the open island is here.
pub const HIGH: f32 = 341.0;
const TOP: f32 = 54.0;
const WIDE: f32 = OPEN.0 - 32.0;
const HERO_H: f32 = 172.0;
const GAP: f32 = 9.0;
/// The big one and those under it.
const SEEN: usize = 4;
const TABLE: &[&str] = &["M4 6h16M4 12h16M4 18h16"];
const DAY: Font = font(12.5, 500);
const HOUR: Font = Font { tabular: true, ..font(13.0, 600) };

/// It is shown so. A moving theme keeps the list.
// shortcut: a moving theme's effect is made for one height, make it for both to have the big match there too
pub fn roomy(f: &Facts) -> bool {
    f.tab == MATCHES && f.wide && f.matches.is_some() && !theme::moving()
}
/// The open island's size with this tab.
pub fn open_size(f: &Facts) -> (f32, f32, f32) {
    if roomy(f) { (OPEN.0, HIGH, OPEN.2) } else { OPEN }
}
/// How far the wheel goes in either.
pub fn last_seen(f: &Facts) -> usize {
    f.matches.as_ref().map_or(0, |v| if roomy(f) { last_match(v) } else { last_row(v) })
}
pub fn last_match(v: &matches::View) -> usize {
    v.shown(false).len().saturating_sub(SEEN)
}

/// The matches in sight, the big one first: the place in the shown ones and in the view's rows, and the card.
fn cards(x: f32, v: &matches::View) -> Vec<(usize, usize, Rect)> {
    let all = v.shown(false);
    let at = v.at.min(last_match(v));
    let l = &all[at..(at + SEEN).min(all.len())];
    let (under, end) = (l.len().saturating_sub(1), HIGH - 16.0);
    let w = (WIDE - GAP * (under.max(1) - 1) as f32) / under.max(1) as f32;
    let low = TOP + HERO_H + GAP;
    l.iter().enumerate().map(|(k, i)| (at + k, *i, match k {
        0 => Rect::new(x, TOP, WIDE, if under == 0 { end - TOP } else { HERO_H }),
        k => Rect::new(x + (k - 1) as f32 * (w + GAP), low, w, end - low),
    })).collect()
}
fn bell_at(b: Rect, big: bool) -> Rect {
    if big { Rect::new(b.x + b.w - 42.0, b.y + 12.0, 30.0, 30.0) } else { Rect::new(b.x + b.w - 32.0, b.y + 5.0, 26.0, 26.0) }
}

enum Sign<'a> {
    Word(&'static str),
    Crest(&'a str),
    Icon(&'static [&'static str]),
}
/// The round buttons beside the tab's name: all, each team, the leagues' of today, and the standings.
fn chips<'a>(kit: &Kit, x: f32, v: &'a matches::View) -> Vec<(Target, Sign<'a>, Rect)> {
    let (n, others) = (v.teams.len(), v.others());
    let mut l = vec![];
    if n > 1 || others {
        l.push((Target::Chip(0), Sign::Word("All")));
        l.extend(v.teams.iter().enumerate().filter(|_| n > 1).map(|(i, t)| (Target::Chip(i + 1), Sign::Crest(&t.0))));
        // (a few words fit only beside few teams)
        l.extend(others.then_some((Target::Chip(n + 1), if n < 5 { Sign::Word("Today") } else { Sign::Icon(BALL) })));
    }
    if v.leagues {
        l.push((Target::Table(1), Sign::Icon(TABLE)));
    }
    // between the name and the top buttons
    let (from, end) = (x + 4.0 + kit.measure(TAB_NAMES[MATCHES], font(19.0, 700)) + 14.0, x + WIDE - 92.0);
    let word = |s: &Sign| if let Sign::Word(t) = s { kit.measure(t, SWITCH) + 22.0 } else { 0.0 };
    let (words, round) = (l.iter().map(|c| word(&c.1)).sum::<f32>(), l.iter().filter(|c| word(&c.1) == 0.0).count() as f32);
    let gap = if l.len() > 7 { 2.0 } else { 5.0 };
    let side = ((end - from - words - gap * l.len().saturating_sub(1) as f32) / round.max(1.0)).min(28.0);
    let widths: Vec<f32> = l.iter().map(|c| word(&c.1).max(side)).collect();
    let mut at = end - widths.iter().sum::<f32>() - gap * l.len().saturating_sub(1) as f32;
    l.into_iter().zip(widths).map(|((t, sign), w)| {
        let h = if matches!(sign, Sign::Word(_)) { 28.0 } else { w };
        at += w + gap;
        (t, sign, Rect::new(at - w - gap, 28.0 - h / 2.0, w, h))
    }).collect()
}

/// All that can be pressed; a bell comes before the card it lies on.
pub(super) fn next_parts(kit: &Kit, x: f32, v: &matches::View) -> Vec<(Target, Rect)> {
    let mut l: Vec<_> = chips(kit, x, v).into_iter().map(|c| (c.0, c.2)).collect();
    for (k, (n, i, b)) in cards(x, v).into_iter().enumerate() {
        if v.rows[i].can_ring() {
            l.push((Target::RowEnd(n), bell_at(b, k == 0)));
        }
        if v.rows[i].opens {
            l.push((Target::Row(n), b));
        }
    }
    l
}

/// "10:00 PM" as its two parts.
fn hour(o: &matches::Row) -> (&str, &str) {
    if o.hour.is_empty() { ("TBD", "") } else { o.hour.split_once(' ').unwrap_or((&o.hour, "")) }
}

impl Scene {
    pub(super) fn next_match(&self, kit: &Kit, s: &Surface, r: Rect, v: &matches::View, t: &Touch) -> Result<()> {
        let x = r.x + 16.0;
        for (at, sign, b) in chips(kit, x, v) {
            let (on, h, b) = (at == Target::Chip(v.pick), t.hover[at.index()], s.snap_rect(b));
            s.fill(b, b.h / 2.0, if on { white(0.94) } else { white(0.08 + 0.12 * h) })?;
            let ink = if on { INK } else { SOFT.mix(WHITE, h) };
            let mid = |side: f32| Rect::new(b.x + (b.w - side) / 2.0, b.y + (b.h - side) / 2.0, side, side);
            match sign {
                Sign::Word(w) => self.middle(kit, s, b, w, SWITCH, b.y + (b.h - kit.line(SWITCH)) / 2.0, ink)?,
                Sign::Crest(id) => {
                    let c = mid((b.w * 0.68).min(CREST));
                    self.crest_in(s, id, c)?
                }
                Sign::Icon(i) => s.icon(kit, i, mid((b.w * 0.5).min(14.0)), S, ink)?,
            }
        }
        let l = cards(x, v);
        if l.is_empty() {
            return self.middle(kit, s, r, "No matches here yet", font(14.0, 500), 180.0, quiet());
        }
        for (k, (n, i, b)) in l.into_iter().enumerate() {
            let (o, b) = (&v.rows[i], s.snap_rect(b));
            let h = if o.opens { t.hover[Target::Row(n).index()] } else { 0.0 };
            if k == 0 { self.hero(kit, s, b, o, h)? } else { self.mini(kit, s, b, o, h)? }
            if o.can_ring() {
                let (bell, h) = (s.snap_rect(bell_at(b, k == 0)), t.hover[Target::RowEnd(n).index()]);
                let rest = if k > 0 { 0.0 } else if o.bell { 0.18 } else { 0.07 };
                s.fill(bell, bell.w / 2.0, if o.bell { MINT.alpha(rest + 0.14 * h) } else { white(rest + 0.12 * h) })?;
                s.icon(kit, if o.bell { BELL } else { BELL_OFF }, bell.inset((bell.w - 15.0) / 2.0), S, if o.bell { MINT } else { quiet().mix(WHITE, h) })?;
            }
        }
        Ok(())
    }

    /// The big one: its two teams, and the hour or the score between them.
    fn hero(&self, kit: &Kit, s: &Surface, b: Rect, o: &matches::Row, h: f32) -> Result<()> {
        let m = &o.of;
        s.linear(b, 24.0, b, 180.0, &[(0.0, white(0.12 + 0.05 * h)), (1.0, white(0.05 + 0.05 * h))])?;
        s.text(kit, &m.league, font(12.0, 500), b.x + 16.0, b.y + 18.0, 0.0, 260.0, false, quiet())?;
        let (mid, y) = (b.x + b.w / 2.0, b.y + 48.0 + (b.h - HERO_H) / 2.0);
        let name = font(15.0, 600);
        for (i, side) in m.sides.iter().enumerate() {
            let c = mid + if i == 0 { -154.0 } else { 154.0 };
            self.crest_in(s, &side.id, Rect::new(c - CREST_HERO / 2.0, y, CREST_HERO, CREST_HERO))?;
            let w = kit.measure(&side.name, name).min(150.0);
            self.say_mid(kit, s, &side.name, name, c - w / 2.0, y + 74.0, w + 0.5, WHITE)?;
        }
        let (live, over) = (m.stage == Stage::Live, m.stage == Stage::Over);
        self.middle(kit, s, b, &o.day, DAY, y + 1.0, if live { MINT } else { SOFT })?;
        let big = Font { size: 34.0, weight: 700, ..TIME };
        let small = font(15.0, 600);
        let total = score(m);
        let (said, half) = if live || over { (total.as_str(), "") } else { hour(o) };
        let (w, more) = (kit.measure(said, big), if half.is_empty() { 0.0 } else { kit.measure(half, small) + 4.0 });
        let (from, top) = (mid - (w + more) / 2.0, y + 43.0 - kit.line(big) / 2.0);
        s.text(kit, said, big, from, top, 0.0, 200.0, false, WHITE)?;
        // (on the same line as the hour: what is over it is about four fifths of a text)
        s.text(kit, half, small, from + w + 4.0, top + 0.8 * (kit.line(big) - kit.line(small)), 0.0, 60.0, false, WHITE)?;
        let tag = if live { m.clock.as_str() } else if over { "Full time" } else { o.left.as_str() };
        if !tag.is_empty() {
            let f = font(12.0, 600);
            let w = kit.measure(tag, f) + 22.0;
            let p = s.snap_rect(Rect::new(mid - w / 2.0, y + 70.0, w, 24.0));
            s.fill(p, 12.0, if over { white(0.1) } else { MINT.alpha(0.16) })?;
            self.middle(kit, s, p, tag, f, p.y + (p.h - kit.line(f)) / 2.0, if over { SOFT } else { MINT })?;
        }
        Ok(())
    }

    /// One after it: its day, the two crests, and the hour or the score.
    fn mini(&self, kit: &Kit, s: &Surface, b: Rect, o: &matches::Row, h: f32) -> Result<()> {
        let (m, live) = (&o.of, o.of.stage == Stage::Live);
        s.fill(b, 19.0, white(0.07 + 0.06 * h))?;
        s.text(kit, &o.day, font(13.0, 500), b.x + 13.0, b.y + 18.0 - kit.line(font(13.0, 500)) / 2.0, 0.0, b.w - 48.0, false, if live { MINT } else { SOFT })?;
        let (side, line) = (CREST_MID, b.y + b.h - 11.0 - CREST_MID / 2.0);
        for (i, t) in m.sides.iter().enumerate() {
            self.crest_in(s, &t.id, Rect::new(b.x + 12.0 + i as f32 * (side + 7.0), line - side / 2.0, side, side))?;
        }
        let mut right = b.x + b.w - 13.0;
        let y = |f: Font| line - kit.line(f) / 2.0;
        if m.stage == Stage::Soon {
            let (said, half) = hour(o);
            let small = font(10.0, 600);
            if !half.is_empty() {
                self.to_right(kit, s, half, small, right, y(HOUR) + 0.8 * (kit.line(HOUR) - kit.line(small)), 0.0, SOFT)?;
                right -= kit.measure(half, small) + 2.5;
            }
            self.to_right(kit, s, said, HOUR, right, y(HOUR), 0.0, WHITE)?;
            right -= kit.measure(said, HOUR);
        } else {
            self.to_right(kit, s, &score(m), HOUR, right, y(HOUR), 0.0, if live { MINT } else { SOFT })?;
            right -= kit.measure(&score(m), HOUR);
        }
        // a card that is wide enough says who they are
        let (names, f, from) = (format!("{} - {}", m.sides[0].name, m.sides[1].name), font(13.5, 600), b.x + 12.0 + 2.0 * side + 19.0);
        if from + kit.measure(&names, f) + 12.0 <= right {
            s.text(kit, &names, f, from, y(f), 0.0, 1000.0, false, WHITE)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matches::{Match, Row, View};

    #[test]
    fn everything_has_its_place_and_every_match_comes_in_sight() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        for (teams, rows) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (8, 9)] {
            let mut v = View { leagues: true, ..Default::default() };
            v.rows = (0..rows).map(|i| Row { of: Match { id: i.to_string(), ..Default::default() }, opens: true, ours: i != 1, ..Default::default() }).collect();
            v.teams = (0..teams).map(|i| (i.to_string(), "Borussia Monchengladbach".into())).collect();
            let mut met = std::collections::BTreeSet::new();
            for at in 0..=last_match(&v) {
                v.at = at;
                let l = next_parts(&kit, 0.0, &v);
                for (i, (t, b)) in l.iter().enumerate() {
                    // clear of the tab's name on the left, of the top buttons, and of the island's edge
                    let top = b.y < 47.0;
                    assert!(b.x >= if top { 82.0 } else { 0.0 } && b.x + b.w <= if top { WIDE - 82.0 } else { WIDE } + 0.01 && b.y + b.h <= HIGH - 15.9, "{teams}: {t:?} {b:?}");
                    assert!(b.w >= 17.0 && b.h >= 17.0, "{teams}: {t:?} {b:?}");
                    assert!(l[..i].iter().all(|(o, a)| o.index() != t.index() && (a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y || b.y + b.h <= a.y || matches!((o, t), (Target::RowEnd(_), Target::Row(_))))), "{teams}: {t:?}");
                }
                met.extend(cards(0.0, &v).iter().map(|c| c.1));
            }
            assert_eq!(met.len(), v.shown(false).len());
        }
    }
}
