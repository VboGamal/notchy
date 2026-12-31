// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! "Send and receive" in the Clipboard tab: the code for the phone's camera, what comes from it, and
//! the files chosen for it beside the code (or dropped on the island). One page on the phone does both.
use super::*;
use crate::{lists::Kind, qr};

const WAIT: Duration = Duration::from_secs(180);
/// once a phone is in: that long after the last thing that came
const STAY: Duration = Duration::from_secs(600);

pub(super) struct Phone {
    server: phone::Server,
    code: qr::Code,
    joined: bool,
    /// when it stops listening
    pub(super) until: Instant,
}

impl App {
    /// The button: the code, a new one if a phone has used it and left.
    pub(super) fn from_phone(&mut self, now: Instant) {
        if let Some(p) = self.phone.as_mut().filter(|p| p.joined && p.server.live()) {
            p.until = now + STAY;
            self.pinned = false;
            return self.show_code(now, "Connected");
        }
        if self.serve(now) {
            self.show_code(now, "Waiting");
        }
    }

    /// "Choose files": which ones, asked in a process of its own (Windows' dialog leaves tens of MB behind).
    pub(super) fn pick_files(&mut self) {
        static ASKING: AtomicBool = AtomicBool::new(false);
        self.pinned = false;
        if self.trial.hidden {
            return self.sent.push("pick files".into());
        }
        if ASKING.swap(true, Relaxed) {
            return;
        }
        let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let out = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--pick").stderr(std::process::Stdio::null()).output());
            ASKING.store(false, Relaxed);
            let files: Vec<PathBuf> = out.map_or(vec![], |o| String::from_utf8_lossy(&o.stdout).lines().map(PathBuf::from).collect());
            if !files.is_empty() {
                let _ = tx.send(Event::Files(files));
                let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
            }
        });
    }

    /// The files for the phone: on its page if that is open, or with a new code.
    pub(super) fn to_phone(&mut self, now: Instant, mut files: Vec<PathBuf>) {
        // shortcut: no folders, they would have to be zipped first
        files.retain(|f| f.is_file());
        if files.is_empty() {
            return self.toast(now, Toast { note: Note::Words, label: "Only files can go to the phone".into(), ..Default::default() }, 3000);
        }
        // a phone that locked meanwhile finds them on the same page when it wakes
        if let Some(p) = self.phone.as_mut().filter(|p| p.joined) {
            p.until = now + STAY;
            p.server.give(files);
            if !p.server.live() {
                self.pinned = false;
                return self.show_code(now, "Open your phone");
            }
            return self.toast(now, Toast { note: Note::Video, label: "Ready on your phone".into(), ..Default::default() }, 2500);
        }
        if self.serve(now) {
            self.phone.as_ref().unwrap().server.give(files);
            self.show_code(now, "Waiting");
        }
    }

    /// Whether there is a server that no phone has joined yet; what went wrong is said.
    fn serve(&mut self, now: Instant) -> bool {
        if self.phone.as_ref().is_none_or(|p| p.joined) {
            let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
            let tell = move |n| {
                let _ = tx.send(Event::Phone(n));
                let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
            };
            // hidden: this computer alone, and no question from the firewall
            let ip = if self.trial.hidden { Some([127, 0, 0, 1].into()) } else { phone::address() };
            let Some(ip) = ip else {
                self.toast(now, Toast { note: Note::NetOff, label: "Connect this PC to your Wi-Fi first".into(), value: " ".into(), ..Default::default() }, 4000);
                return false;
            };
            let dir = if self.trial.hidden { self.dir.clone() } else { nova_services::downloads::downloads_folder().into() };
            let made = phone::Server::start(ip, dir.join("Notchy"), tell).ok().and_then(|server| Some((qr::code(&server.url)?, server)));
            let Some((code, server)) = made else {
                self.toast(now, Toast { note: Note::Words, label: "Couldn't reach the phone".into(), ..Default::default() }, 4000);
                return false;
            };
            if self.trial.hidden {
                // for a browser that plays the phone
                let _ = std::fs::write(self.dir.join("phone.txt"), &server.url);
            }
            self.phone = Some(Phone { server, code, joined: false, until: now });
        }
        if let Some(p) = &mut self.phone {
            p.until = now + WAIT;
        }
        self.pinned = false;
        true
    }

    fn show_code(&mut self, now: Instant, state: &str) {
        let Some(p) = &self.phone else { return };
        let value = match p.server.giving() {
            1 if !p.joined => "1 file ready".into(),
            n if n > 1 && !p.joined => format!("{n} files ready"),
            _ => state.into(),
        };
        // long enough to reach for "Choose files"
        let ms = if p.joined { 6000 } else { (p.until - now).as_millis() as u64 };
        self.toast(now, Toast { note: Note::Phone, stays: true, label: "Send and receive".into(), value, code: Some(p.code), ..Default::default() }, ms);
    }

    /// Time passes: the code comes back after another alert took its place, and all ends in time.
    pub(super) fn look_at_phone(&mut self, now: Instant) {
        let Some(p) = &mut self.phone else { return };
        if now >= p.until {
            if p.server.busy() {
                p.until = now + Duration::from_secs(5);
            } else {
                self.phone = None;
            }
        } else if !p.joined && self.toast_until.is_none() {
            self.show_code(now, "Waiting");
        }
    }

    pub(super) fn phoned(&mut self, now: Instant, n: phone::News) {
        if let Some(p) = &mut self.phone {
            (p.joined, p.until) = (true, now + STAY);
        }
        match n {
            phone::News::Joined => self.show_code(now, "Connected"),
            phone::News::Took => self.toast(now, Toast { note: Note::Video, label: "Sent to your phone".into(), ..Default::default() }, 2500),
            phone::News::Text(t) => {
                if t.trim().is_empty() {
                    return;
                }
                self.lists.arrived(t.clone(), Kind::Text);
                self.show_lists();
                let link = matches!(nova_services::smartclip::classify(t.trim()), Ok(Some(v)) if v["type"] == "url");
                let short: String = t.chars().take(200).collect();
                let value = short.split_whitespace().collect::<Vec<_>>().join(" ");
                // a link can be opened too (its size says so to came_buttons)
                let size = (link as u8 as f32, 0.0);
                self.toast(now, Toast { note: Note::Phone, stays: true, label: if link { "Link from your phone" } else { "Text from your phone" }.into(), value, size, ..Default::default() }, 9000);
                self.act = Some(if link { Act::Link(t.trim().into()) } else { Act::Copy(t) });
            }
            phone::News::File(f, size) => {
                self.lists.arrived(f.to_string_lossy().into(), phone::kind(&f));
                self.show_lists();
                // those that come while the alert is up are told together
                let mut l = match self.act.take() {
                    Some(Act::Phone(l)) if self.toast_until.is_some() && self.facts.toast.note == Note::Phone => l,
                    _ => vec![],
                };
                l.push((f, size));
                let first = phone::kind(&l[0].0);
                let kind = if l.iter().all(|f| phone::kind(&f.0) == first) { first } else { Kind::File };
                let what = ["Text", "Photo", "Video", "File"][kind as usize];
                let total = phone::size(l.iter().map(|f| f.1).sum());
                let (label, value) = match &l[..] {
                    [(f, _)] => (format!("{what} from your phone"), format!("{}, {total}", f.file_name().unwrap_or_default().to_string_lossy())),
                    _ => (format!("{} {}s from your phone", l.len(), what.to_lowercase()), total),
                };
                self.toast(now, Toast { note: Note::Phone, stays: true, label, value, kind, ..Default::default() }, 9000);
                self.act = Some(Act::Phone(l));
            }
        }
    }

    /// "Choose files" leaves the code where it is, a press beside it puts it away; on what came, its buttons (anywhere else is the main one).
    pub(super) fn press_phone(&mut self, now: Instant, (x, y): (f32, f32)) {
        if self.facts.toast.code.is_some() && choose_button(&self.kit, self.island(now)).has(x, y) {
            self.down = None;
            return self.pick_files();
        }
        (self.down, self.hover) = (None, false);
        if self.facts.toast.code.is_some() {
            self.toast_until = None;
            if self.phone.as_ref().is_some_and(|p| !p.joined) {
                self.phone = None;
            }
            return;
        }
        let copy = came_buttons(&self.kit, self.island(now), &self.facts.toast).iter().any(|(b, r)| *b == "Copy" && r.has(x, y));
        self.toast_until = None;
        match self.act.take() {
            Some(Act::Phone(l)) if copy => self.copy_files(now, &l.into_iter().map(|f| f.0).collect::<Vec<_>>()),
            Some(Act::Link(t)) if copy => self.act(now, Act::Copy(t)),
            Some(a) => self.act(now, a),
            None => {}
        }
    }

    pub(super) fn copy_files(&mut self, now: Instant, files: &[PathBuf]) {
        let ok = if self.trial.hidden {
            self.sent.push(format!("copy {} files", files.len()));
            true
        } else {
            record::copy(self.hwnd, files).is_ok()
        };
        self.toast(now, Toast { note: Note::Video, label: if ok { "Copied" } else { "Couldn't copy it" }.into(), ..Default::default() }, 1600);
    }
}
