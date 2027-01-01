// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What the user is told of a match and when: by its teams' choices in Settings, or by its own bell.
use std::collections::{HashMap, HashSet};

use nova_core::settings::Store;
use serde_json::{json, Value};

use crate::matches::{Follow, Match, Stage};

const FILE: &str = "match-bells.json";
const MINUTE: f64 = 60e3;
/// Line-ups come about an hour before the start; from then on they are looked for this often.
const LINEUPS_FROM: f64 = 75.0 * MINUTE;
const LINEUPS_EVERY: f64 = 2.0 * MINUTE;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Wants {
    pub start: bool,
    pub lineup: bool,
    pub goals: bool,
}
impl Wants {
    pub fn any(self) -> bool {
        self.start || self.lineup || self.goals
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Say {
    /// it starts in so many minutes
    Start(u32),
    /// who plays is known
    Lineup,
}

#[derive(Default)]
pub struct Alerts {
    /// the bells pressed against what the teams' choices say, and when each match starts
    bells: HashMap<String, (bool, f64)>,
    /// shortcut: kept in memory only, so an alert comes again if Notchy restarts just before a match
    said: HashSet<String>,
    /// the matches whose line-ups are out
    out: HashSet<String>,
    asked: f64,
}

/// What the choices of the match's teams say; two of them play each other: either's.
fn by_teams(f: &Follow, m: &Match) -> Wants {
    f.teams.iter().filter(|t| m.has(&t.id)).fold(Wants::default(), |w, t| Wants { start: w.start || t.start, lineup: w.lineup || t.lineup, goals: w.goals || t.goals })
}

impl Alerts {
    pub fn load(s: &Store) -> Alerts {
        let v = s.load(FILE).unwrap_or(Value::Null);
        let bells = v.as_object().into_iter().flatten().filter_map(|(id, v)| Some((id.clone(), (v[0].as_bool()?, v[1].as_f64()?))));
        Alerts { bells: bells.collect(), ..Default::default() }
    }
    /// The bells of matches long over are left out.
    pub fn save(&mut self, s: &Store, now: f64) {
        self.bells.retain(|_, b| now < b.1 + 24.0 * 60.0 * MINUTE);
        let v: serde_json::Map<_, _> = self.bells.iter().map(|(id, (on, at))| (id.clone(), json!([on, at]))).collect();
        let _ = s.save(FILE, &v.into());
    }

    pub fn wants(&self, f: &Follow, m: &Match) -> Wants {
        self.bells.get(&m.id).map_or_else(|| by_teams(f, m), |(on, _)| Wants { start: *on, lineup: *on, goals: *on })
    }
    /// One of the teams' matches, or one whose bell was turned on.
    pub fn follows(&self, f: &Follow, m: &Match) -> bool {
        f.has(m) || self.bells.get(&m.id).is_some_and(|b| b.0)
    }
    /// The match's bell is pressed. Turned on again it goes back to what its teams' choices say.
    pub fn turn(&mut self, f: &Follow, m: &Match) {
        let on = !self.wants(f, m).any();
        if by_teams(f, m).any() == on {
            self.bells.remove(&m.id);
        } else {
            self.bells.insert(m.id.clone(), (on, m.start));
        }
    }

    /// The matches whose line-ups are to be asked for now.
    pub fn ask(&mut self, f: &Follow, l: &[&Match], now: f64) -> Vec<Match> {
        if now < self.asked + LINEUPS_EVERY {
            return vec![];
        }
        let near = |m: &&&Match| m.stage == Stage::Soon && !m.tbd && now >= m.start - LINEUPS_FROM && now < m.start;
        let l: Vec<Match> = l.iter().filter(near).filter(|m| !self.out.contains(&m.id) && self.wants(f, m).lineup).map(|m| (*m).clone()).collect();
        if !l.is_empty() {
            self.asked = now;
        }
        l
    }
    pub fn came(&mut self, out: Vec<String>) {
        self.out.extend(out);
    }

    /// The next thing to say, once each.
    pub fn due(&mut self, f: &Follow, l: &[&Match], now: f64) -> Option<(Match, Say)> {
        for m in l.iter().filter(|m| m.stage == Stage::Soon && !m.tbd && now < m.start) {
            let (w, left) = (self.wants(f, m), (m.start - now) / MINUTE);
            // (put off, it is said again)
            if w.start && left <= f.before as f64 && self.said.insert(format!("{} {}", m.id, m.start)) {
                return Some(((*m).clone(), Say::Start(left.ceil() as u32)));
            }
            if w.lineup && self.out.contains(&m.id) && self.said.insert(format!("{} lineup", m.id)) {
                return Some(((*m).clone(), Say::Lineup));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matches::{Side, Team};

    fn of(id: &str, home: &str, away: &str) -> Match {
        let side = |id: &str| Side { id: id.into(), ..Default::default() };
        Match { id: id.into(), start: 1e12, sides: [side(home), side(away)], ..Default::default() }
    }
    fn follow(teams: &[(&str, bool, bool, bool)]) -> Follow {
        Follow { teams: teams.iter().map(|t| Team { id: t.0.into(), name: t.0.into(), start: t.1, lineup: t.2, goals: t.3 }).collect(), ..Default::default() }
    }

    #[test]
    fn a_bell_goes_over_its_teams_choices_and_back() {
        let f = follow(&[("83", true, false, false), ("86", false, false, true)]);
        let (mut a, all) = (Alerts::default(), Wants { start: true, lineup: true, goals: true });
        let (own, both, other) = (of("1", "83", "5"), of("2", "86", "83"), of("3", "5", "6"));
        assert_eq!(a.wants(&f, &both), Wants { start: true, lineup: false, goals: true });
        assert!(a.follows(&f, &own) && !a.follows(&f, &other) && !a.wants(&f, &other).any());
        a.turn(&f, &own);
        a.turn(&f, &other);
        assert!(!a.wants(&f, &own).any() && a.follows(&f, &own), "silent, but still the team's");
        assert!(a.wants(&f, &other) == all && a.follows(&f, &other));
        a.turn(&f, &own);
        a.turn(&f, &other);
        assert_eq!((a.wants(&f, &own), a.bells.len()), (Wants { start: true, ..Default::default() }, 0));
    }

    #[test]
    fn the_bells_are_kept_until_the_match_is_long_over() {
        let dir = std::env::temp_dir().join(format!("notchy-bells-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (s, f, mut a) = (Store::new(dir.clone()), follow(&[("83", true, true, true)]), Alerts::default());
        a.turn(&f, &of("1", "83", "5"));
        a.save(&s, 1e12);
        assert_eq!(Alerts::load(&s).bells, a.bells);
        a.save(&s, 1e12 + 25.0 * 3600e3);
        assert!(Alerts::load(&s).bells.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn each_thing_is_said_once_and_in_time() {
        let f = Follow { before: 30, ..follow(&[("83", true, true, true)]) };
        let (mut a, m, quiet) = (Alerts::default(), of("1", "83", "5"), of("9", "5", "6"));
        let l = [&m, &quiet];
        let (mut said, mut asked) = (vec![], vec![]);
        for min in 0..200 {
            let now = m.start + (min as f64 - 180.0) * MINUTE;
            if !a.ask(&f, &l, now).is_empty() {
                asked.push(min);
            }
            if min == 121 {
                a.came(vec!["1".into(), "9".into()]);
            }
            said.extend(a.due(&f, &l, now).map(|(m, s)| (min, m.id, s)));
        }
        // from 75 minutes before, every two, until they came
        assert_eq!((asked[0], asked[1], *asked.last().unwrap()), (105, 107, 121));
        assert_eq!(said, [(121, "1".into(), Say::Lineup), (150, "1".into(), Say::Start(30))]);
        // the computer was opened ten minutes before: both are still said, one after the other
        let mut a = Alerts::default();
        a.came(vec!["1".into()]);
        let now = m.start - 9.5 * MINUTE;
        let two: Vec<_> = (0..3).filter_map(|_| a.due(&f, &l, now)).map(|d| d.1).collect();
        assert_eq!(two, [Say::Start(10), Say::Lineup]);
        assert!(a.due(&f, &[&Match { start: m.start + 20.0 * MINUTE, ..m.clone() }], now).is_some(), "put off");
        assert!(Alerts::default().due(&f, &[&Match { tbd: true, ..m.clone() }], now).is_none());
    }
}
