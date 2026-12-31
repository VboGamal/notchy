// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What the closed notch's face does, and the AI's state beside it.
use super::*;

impl App {
    /// What the chosen look of the closed notch shows, once a second.
    pub(super) fn look_at_face(&mut self, ms: f64) {
        let face = self.facts.face;
        let mut idle = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let asleep = matches!(face, Face::Eyes | Face::Cat) && !self.trial.hidden && unsafe { GetLastInputInfo(&mut idle).as_bool() && (windows::Win32::System::SystemInformation::GetTickCount64() as u32).wrapping_sub(idle.dwTime) > ASLEEP_AFTER };
        let ring = (face == Face::Ring).then(|| {
            let next = self.prayer.as_ref().map(|p| p.view(ms, false));
            let near = next.and_then(|v| {
                let secs = v.left.split(':').fold(0, |n, p| n * 60 + p.parse::<u32>().unwrap_or(0));
                (secs <= 1800).then(|| ((100 - secs / 18) as f32 / 100.0, Rgba(255.0, 212.0, 121.0, 1.0), format!("{} {}", v.name, prayer::short(&v.left))))
            });
            let battery = self.facts.sys.bat.map(|(p, ac)| (p as f32 / 100.0, if ac { Rgba(48.0, 209.0, 88.0, 1.0) } else { Rgba(138.0, 180.0, 255.0, 1.0) }, String::new()));
            near.or(battery)
        }).flatten();
        let today = (face == Face::Match).then(|| self.facts.matches.as_ref()).flatten().filter(|m| m.ours && m.when.0 == "Today" && !m.live()).map(|m| {
            let [a, b] = &m.big.sides;
            let color = |s: &matches::Side| s.colors.first().copied().unwrap_or(Rgba(255.0, 255.0, 255.0, 1.0));
            (format!("{} - {} {}", a.short, b.short, m.when.1).trim_end().to_string(), [color(a), color(b)])
        });
        if (asleep, &ring, &today) != (self.facts.asleep, &self.facts.ring, &self.facts.today) {
            (self.facts.asleep, self.facts.ring, self.facts.today, self.dirty) = (asleep, ring, today, true);
        }
    }

    /// Claude's state, every other second and not under a full screen.
    pub(super) fn look_at_ai(&mut self, ms: f64, first: f64) {
        if !self.features.bool("aiStatus") {
            self.ai_view = None;
        } else if !self.trial.hidden && !self.covered {
            if (ms / 2e3) as u64 != (first / 2e3) as u64 {
                self.ai.look(ms);
            }
            let v = self.ai.view(ms);
            self.say_ai(v);
        }
    }
    pub(super) fn say_ai(&mut self, v: Option<ai::View>) {
        let state = |v: Option<ai::View>| v.map(|v| v.state);
        if state(v) != state(self.ai_view) {
            self.ai_rings = v.is_some_and(|v| v.state != ai::State::Working);
        }
        self.ai_view = v;
    }
}
