// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Memory card's Boost button: its press, its work in the back, and the time its picture needs.
use super::*;

/// The work can be done in a blink: the button is seen pulling for at least this long.
const LEAST: Duration = Duration::from_millis(1600);

/// One press, from start to end.
#[derive(Default)]
pub(super) struct Pull {
    from: Option<Instant>,
    /// done, but not told before `LEAST`
    held: Option<crate::boost::Done>,
    end: Option<Instant>,
}

impl App {
    pub(super) fn boost(&mut self) {
        if self.facts.sys.boost == system::Boost::Busy {
            return;
        }
        // a hidden trial cleans only a folder it was given, and leaves the programs alone
        let (folder, programs) = if self.trial.hidden { (std::env::var_os("NOTCHY_BOOST_DIR").map(Into::into), false) } else { (crate::boost::temp_folder(), true) };
        (self.facts.sys.boost, self.boost_until, self.dirty) = (system::Boost::Busy, None, true);
        self.pull = Pull { from: Some(Instant::now()), ..Pull::default() };
        self.in_the_back(move || Event::Boosted(crate::boost::run(folder, programs)));
    }

    pub(super) fn boosted(&mut self, now: Instant, d: crate::boost::Done) {
        if self.trial.hidden {
            self.sent.push(format!("boosted {}", d.said));
        }
        // the number goes down while the drops still leave the bar
        let rest = self.pull.from.map_or(0.0, |t| (t + LEAST).saturating_duration_since(now).as_secs_f32());
        self.m.loads[2].go(now, (d.ram * 100.0).round() / 100.0, rest.max(0.8), 0.0, EASE);
        if let Some(n) = &mut self.facts.sys.stats {
            n.ram = d.ram;
        }
        self.pull.held = Some(d);
    }

    /// Tells what it did once it was seen working, and takes that back after a while.
    pub(super) fn boost_ends(&mut self, now: Instant) {
        if self.pull.from.is_none_or(|t| now >= t + LEAST) {
            if let Some(d) = self.pull.held.take() {
                (self.facts.sys.boost, self.boost_until, self.dirty) = (system::Boost::Done { was: d.was, said: d.said }, Some(now + Duration::from_secs(10)), true);
                self.pull.end = Some(now);
            }
        }
        if self.boost_until.is_some_and(|t| now >= t) {
            (self.boost_until, self.facts.sys.boost, self.dirty) = (None, system::Boost::Idle, true);
        }
    }

    /// Its picture moves: true while there is more of it.
    pub(super) fn pull_step(&mut self, now: Instant) -> bool {
        let since = |t: Instant| (now - t).as_secs_f32();
        let seen = self.mode == Mode::Open && self.facts.tab == 4;
        let was = self.facts.sys.pull.is_some();
        self.facts.sys.pull = self.pull.from.map(|t| (since(t), self.pull.end.map(since))).filter(|p| seen && p.1.is_none_or(|d| d < crate::scene::PULL_AFTER));
        self.dirty |= was && self.facts.sys.pull.is_none();
        self.facts.sys.pull.is_some()
    }
}
