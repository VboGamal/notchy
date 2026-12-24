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

    fn in_the_back(&self, work: impl FnOnce() -> News + Send + 'static) {
        let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let _ = tx.send(Event::Update(work()));
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        });
    }

    /// Each second: asks GitHub when it is time, and the user once the notch is free.
    pub(super) fn look_for_update(&mut self, now: Instant) {
        if !self.features.bool("updateCheck") {
            self.update = None;
            return;
        }
        if now >= self.update_at && !self.full && !self.updating {
            self.update_at = now + DAY;
            if let Some(feed) = self.feed() {
                self.in_the_back(move || match update::check(&feed) {
                    Ok(Some(r)) => News::Found(r),
                    Ok(None) => News::Got(None),
                    Err(()) => News::Unreached,
                });
            }
        }
        // a restart would end a recording, a timer or what the phone is sending
        let free = self.shown && !self.full && self.mode < Mode::Toast && self.toast_until.is_none() && self.card.is_none() && !self.quiet() && self.take.is_none() && self.phone.is_none() && !self.timer.active() && self.alarm.is_none();
        let Some(r) = self.update.as_ref().filter(|_| free && !self.updating && now >= self.ask_at) else { return };
        let label = format!("Notchy {} is ready", r.version);
        // no answer is "Later"
        self.ask_at = now + DAY;
        self.toast(now, Toast { note: Note::Update, stays: true, label, value: format!("You have {}", update::VERSION), ..Default::default() }, 30_000);
    }

    /// A press on the question: its Update button, and anywhere else is "Later".
    pub(super) fn press_update(&mut self, now: Instant, (x, y): (f32, f32)) {
        (self.down, self.hover) = (None, false);
        let yes = came_buttons(&self.kit, self.island(now), &self.facts.toast).iter().any(|(b, r)| *b == "Update" && r.has(x, y));
        self.toast_until = None;
        self.ask_at = now + DAY;
        let (Some(r), Some(feed), true) = (self.update.clone(), self.feed(), yes) else { return };
        self.updating = true;
        self.toast(now, Toast { note: Note::Words, label: format!("Downloading Notchy {}", r.version), ..Default::default() }, 300_000);
        self.in_the_back(move || News::Got(update::download(&feed, &r)));
    }

    pub(super) fn update_news(&mut self, now: Instant, n: News) {
        match n {
            News::Found(r) => self.update = Some(r),
            // no internet just then: again in an hour, not tomorrow
            News::Unreached => self.update_at = now + HOUR,
            News::Got(exe) if self.updating => {
                self.updating = false;
                if exe.is_some_and(|exe| self.restart_as(&exe)) {
                    let _ = unsafe { DestroyWindow(self.hwnd) };
                } else {
                    self.toast(now, Toast { note: Note::Words, label: "Couldn't update. It will ask again".into(), ..Default::default() }, 4000);
                }
            }
            News::Got(_) => {}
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
