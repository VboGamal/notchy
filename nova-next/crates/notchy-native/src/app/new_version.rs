// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! A new version: looked for once a day, asked about on the notch, and put in place only on "Update".
use super::*;
use crate::update;

const DAY: Duration = Duration::from_secs(24 * 3600);
const HOUR: Duration = Duration::from_secs(3600);

pub enum News {
    Found(Release),
    Unreached,
    Got(Option<Vec<u8>>),
}
pub use update::Release;

impl App {
    /// A hidden trial asks only a server of its own.
    fn feed(&self) -> Option<String> {
        if self.trial.hidden { std::env::var("NOTCHY_UPDATE_FEED").ok() } else { Some(update::FEED.into()) }
    }

    /// Each second: asks GitHub when it is time, and the user once the notch is free.
    pub(super) fn look_for_update(&mut self, now: Instant) {
        // the Store updates its own
        if startup::store() {
            return;
        }
        // switched off, unless the user asked just now
        if !self.features.bool("updateCheck") && !self.updating && !self.install_now {
            self.update = None;
            return;
        }
        if now >= self.update_at && !self.full && !self.updating {
            self.update_at = now + DAY;
            self.ask_github();
        }
        let free = self.shown && !self.full && (self.mode < Mode::Toast || (self.kept_open() && !self.active && !self.facts.lists.typing)) && self.toast_until.is_none() && self.card.is_none() && !self.quiet() && !self.busy();
        let Some(r) = self.update.as_ref().filter(|_| free && !self.updating && now >= self.ask_at) else { return };
        let label = format!("Notchy {} is ready", r.version);
        // no answer is "Later"
        self.ask_at = now + DAY;
        self.toast(now, Toast { note: Note::Update, stays: true, label, value: format!("You have {}", update::VERSION), ..Default::default() }, 30_000);
    }

    fn ask_github(&mut self) {
        if let Some(feed) = self.feed() {
            self.in_the_back(move || Event::Update(match update::check(&feed) {
                Ok(Some(r)) => News::Found(r),
                Ok(None) => News::Got(None),
                Err(()) => News::Unreached,
            }));
        }
    }

    /// A restart would end a recording, a timer or what the phone is sending.
    fn busy(&self) -> bool {
        self.take.is_some() || self.phone.is_some() || self.timer.active() || self.alarm.is_some()
    }

    /// "Update now" in Settings.
    pub(super) fn update_now(&mut self) {
        if !self.updating {
            self.install_now = true;
            self.ask_github();
        }
    }

    fn fetch(&mut self, now: Instant) {
        let (Some(r), Some(feed)) = (self.update.clone(), self.feed()) else { return };
        self.updating = true;
        self.toast(now, Toast { note: Note::Words, label: format!("Downloading Notchy {}", r.version), ..Default::default() }, 300_000);
        self.in_the_back(move || Event::Update(News::Got(update::download(&feed, &r))));
    }

    /// A press on the question: its Update button, and anywhere else is "Later".
    pub(super) fn press_update(&mut self, now: Instant, (x, y): (f32, f32)) {
        (self.down, self.hover) = (None, false);
        let yes = came_buttons(&self.kit, self.island(now), &self.facts.toast).iter().any(|(b, r)| *b == "Update" && r.has(x, y));
        self.toast_until = None;
        self.ask_at = now + DAY;
        if yes {
            self.fetch(now);
        }
    }

    pub(super) fn update_news(&mut self, now: Instant, n: News) {
        match n {
            News::Found(r) => {
                self.update = Some(r);
                if std::mem::take(&mut self.install_now) {
                    // with something running that a restart would end, it asks when that is over
                    if self.busy() {
                        self.ask_at = now;
                    } else {
                        self.fetch(now);
                    }
                }
            }
            // no internet just then: again in an hour, not tomorrow
            News::Unreached => {
                self.update_at = now + HOUR;
                if std::mem::take(&mut self.install_now) {
                    self.toast(now, Toast { note: Note::Words, label: "Couldn't check for updates".into(), ..Default::default() }, 4000);
                }
            }
            News::Got(exe) if self.updating => {
                self.updating = false;
                if exe.is_some_and(|exe| self.restart_as(&exe)) {
                    let _ = unsafe { DestroyWindow(self.hwnd) };
                } else {
                    self.toast(now, Toast { note: Note::Words, label: "Couldn't update. It will ask again".into(), ..Default::default() }, 4000);
                }
            }
            News::Got(_) => self.install_now = false,
        }
    }

    /// The new exe in this one's place, started to take over once this one is gone.
    fn restart_as(&mut self, exe: &[u8]) -> bool {
        let Some(r) = &self.update else { return false };
        let Ok(current) = std::env::current_exe() else { return false };
        let startup = startup::on();
        let Ok(new) = update::install(&current, &r.version, exe) else { return false };
        let mut next = std::process::Command::new(&new);
        next.args(["--updated", &std::process::id().to_string(), if startup { "1" } else { "0" }]);
        if self.trial.hidden {
            next.arg(self.trial.film.clone().unwrap_or_default());
        }
        let started = next.spawn().is_ok();
        if !started {
            update::undo(&current, &new);
        }
        started
    }
}
