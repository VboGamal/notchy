// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Matches tab, and a goal's banner.
use super::*;
use crate::scene::tall;

impl App {
    /// Asks for the matches when they are due (not over a full screen: a game has the connection to
    /// itself), and shows them as they are at this minute.
    pub(super) fn show_matches(&mut self) {
        // (or on its way open: a line-up's alert was pressed)
        let seen = self.facts.tab == MATCHES && (self.mode == Mode::Open || self.pinned);
        if !seen {
            self.matches.choose(0);
        }
        if !self.trial.hidden && !self.full {
            if let Some(o) = self.matches.order(now_ms(), seen) {
                let (tx, hwnd) = (self.tx.clone(), self.hwnd.0 as isize);
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Matches(o.run()));
                    let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
                });
            }
        }
        let mut v = self.matches.view(now_ms(), &self.zone);
        if let (Some(v), Some(was)) = (&mut v, &self.facts.matches) {
            let last = if self.facts.tall.is_some() { v.shown(true).len().saturating_sub(tall::GAMES) } else if roomy(&self.facts) { last_match(v) } else { last_row(v) };
            v.at = if seen { was.at.min(last) } else { 0 };
            v.goal = was.goal.clone();
        }
        if v != self.facts.matches {
            (self.facts.matches, self.dirty) = (v, true);
        }
        for (id, b) in &self.matches.crests {
            if !self.scene.has_crest(id) {
                self.scene.set_crest(&self.kit, id, b, self.place.k);
                self.dirty = true;
            }
        }
        for (id, b) in &self.matches.badges {
            if !self.scene.has_crest(id) {
                self.scene.set_name(id, b, self.place.k);
                self.dirty = true;
            }
        }
        if self.facts.matches.is_none() && self.facts.tab == MATCHES {
            self.select(Instant::now(), 0);
        }
    }

    pub(super) fn show_goals(&mut self, now: Instant, l: Vec<(matches::Match, matches::Goal)>) {
        self.show_matches();
        self.goals.extend(l);
        self.next_goal(now);
    }
    /// The next song's banner is not shown over a goal's, nor a goal over another match's; the same
    /// match's next one takes its place.
    pub(super) fn next_goal(&mut self, now: Instant) {
        let Some((m, _)) = self.goals.front() else { return };
        let busy = self.peek_until.is_some() && self.facts.matches.as_ref().and_then(|v| v.goal.as_ref()).is_some_and(|g| g.0.id != m.id);
        if let Some(v) = self.facts.matches.as_mut().filter(|_| !busy) {
            (v.goal, self.dirty) = (self.goals.pop_front(), true);
            self.party = (self.mode == Mode::Peek).then_some(now);
            self.peek_until = Some(now + Duration::from_secs(7));
            if !self.glass_asked && !self.solid() {
                self.ask_glass(now);
            }
            self.match_sound();
        }
    }
    pub(super) fn goal_shown(&self) -> bool {
        self.facts.matches.as_ref().is_some_and(|m| m.goal.is_some())
    }
}
