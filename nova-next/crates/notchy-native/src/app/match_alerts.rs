// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What is said of the followed matches: one starts soon, its line-ups are out. (goals.rs has the goals.)
use super::*;
use crate::match_alerts::Say;

impl App {
    /// Once a second: the next thing to say, when nothing else is being said.
    pub(super) fn tell_matches(&mut self, now: Instant, ms: f64) {
        if self.full || self.toast_until.is_some() || self.peek_until.is_some() {
            return;
        }
        if let Some((m, what)) = self.matches.due(ms) {
            self.tell_match(now, ms, m, what);
        }
    }
    pub(super) fn tell_match(&mut self, now: Instant, ms: f64, m: matches::Match, what: Say) {
        let names = format!("{} - {}", m.sides[0].name, m.sides[1].name);
        match what {
            Say::Start(min) => self.toast(now, Toast { note: Note::Kickoff, label: names, value: format!("in {min} min"), ..Default::default() }, 8000),
            Say::Lineup => {
                let hour = Matches::hour(&m, ms, &self.zone);
                let value = if hour.is_empty() { names } else { format!("{names}, {hour}") };
                self.toast(now, Toast { note: Note::Lineup, stays: true, label: "Line-ups are out".into(), value, ids: m.sides.map(|s| s.id), ..Default::default() }, 12_000);
                self.act = Some(Act::Lineup(m.id));
            }
        }
        self.match_sound();
    }
    pub(super) fn match_sound(&self) {
        if self.matches.follow.sound && !self.trial.hidden {
            prayer::play(&[(0.0, 660.0), (0.18, 880.0)], 0.16, 0.02, 0.5);
        }
    }

    /// The pitch comes down with who plays.
    pub(super) fn open_lineups(&mut self, now: Instant, id: String) {
        self.matches.open_lineups(id);
        self.pinned = true;
        self.select(now, MATCHES);
        self.show_matches();
    }

    /// The match in the list's row `n`, counted as it is shown.
    fn match_row(&self, n: usize) -> Option<(usize, matches::Match)> {
        let v = self.facts.matches.as_ref()?;
        let i = *v.shown(self.facts.tall.is_some()).get(n)?;
        Some((i, v.rows[i].of.clone()))
    }
    pub(super) fn press_match(&mut self, t: Target) {
        let big = self.facts.matches.as_ref().and_then(|v| Some((v.big_row()?, v.big.clone())));
        match t {
            Target::Row(n) | Target::Game(n @ 0) => {
                let one = if matches!(t, Target::Row(_)) { self.match_row(n) } else { big };
                if let (Some((i, _)), Some(v)) = (one, &self.facts.matches) {
                    self.matches.open(v, i);
                }
            }
            Target::RowEnd(_) | Target::Game(1) => {
                if let Some((_, m)) = if let Target::RowEnd(n) = t { self.match_row(n) } else { big } {
                    self.matches.bell(&m);
                    self.matches.alerts.save(&Store::new(self.dir.clone()), now_ms());
                }
            }
            Target::Chip(i) => {
                self.matches.choose(i);
                if let Some(v) = &mut self.facts.matches {
                    v.at = 0;
                }
            }
            Target::Table(i) => self.matches.press(i),
            Target::Game(i) => self.matches.turn(i == 3),
            _ => {}
        }
        self.show_matches();
    }
}
