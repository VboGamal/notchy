// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What the Sound tab shows and asks Windows for: the speakers, the microphones and each app's
//! volume (nova_sys::audio, the current Notchy's own code), on a thread of its own.
use std::{sync::mpsc::{Receiver, RecvTimeoutError}, time::Duration};

use nova_sys::audio;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub on: bool,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct App {
    pub pid: u32,
    pub name: String,
    pub vol: f32,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    /// the speakers, the microphones
    pub devices: [Vec<Device>; 2],
    pub apps: Vec<App>,
    /// the open list: 0 speakers, 1 microphones
    pub menu: Option<usize>,
    /// how far the apps are scrolled, CSS px
    pub scroll: f32,
}
impl View {
    /// What was found now. The same apps as last time keep their sliders: one may be held.
    pub fn take(&mut self, devices: [Vec<Device>; 2], apps: Vec<App>) {
        self.devices = devices;
        if !apps.iter().map(|a| a.pid).eq(self.apps.iter().map(|a| a.pid)) {
            self.apps = apps;
            self.scroll = 0.0;
        }
    }
}

pub enum Ask {
    Look,
    App(u32, f32),
    Default(String),
    /// the microphone muted, or on again
    Mic,
}
pub enum Told {
    Found([Vec<Device>; 2], Vec<App>),
    /// muted, and whether the key was pressed
    Mic(bool, bool),
}

/// Answers until the other end is gone; the microphone is looked at every 2 s.
pub fn work(asks: Receiver<Ask>, tell: impl Fn(Told)) {
    let mut known = None;
    let mut mic = |key: bool| {
        if let Ok(on) = audio::mic_muted() {
            if key || known != Some(on) {
                known = Some(on);
                tell(Told::Mic(on, key));
            }
        }
    };
    mic(false);
    loop {
        match asks.recv_timeout(Duration::from_secs(2)) {
            Err(RecvTimeoutError::Timeout) => mic(false),
            Err(RecvTimeoutError::Disconnected) => return,
            Ok(Ask::App(pid, vol)) => audio::set_app_volume(pid, vol),
            Ok(Ask::Mic) => {
                if let Ok(m) = audio::mic_muted() {
                    let _ = audio::set_mic_mute(!m);
                }
                mic(true);
            }
            Ok(ask) => {
                if let Ask::Default(id) = ask {
                    let _ = audio::set_default(&id);
                }
                let list = |mic| audio::devices(mic).unwrap_or_default().into_iter().map(|d| Device { id: d.id, name: d.name, on: d.default }).collect();
                let apps = audio::app_volumes().into_iter().map(|a| App { pid: a.pid, name: a.name, vol: if a.muted { 0.0 } else { a.vol } }).collect();
                tell(Told::Found([list(false), list(true)], apps));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_held_slider_is_left_alone() {
        let app = |pid, vol| App { pid, vol, ..Default::default() };
        let mut v = View { apps: vec![app(1, 0.5)], scroll: 9.0, ..Default::default() };
        v.take(Default::default(), vec![app(1, 0.2)]);
        assert_eq!((v.apps[0].vol, v.scroll), (0.5, 9.0));
        v.take(Default::default(), vec![app(1, 0.2), app(2, 1.0)]);
        assert_eq!((v.apps[0].vol, v.apps.len(), v.scroll), (0.2, 2, 0.0));
    }
}
