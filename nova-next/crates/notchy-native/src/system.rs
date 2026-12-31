// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The System tab's numbers and who uses the microphone or camera, read on a thread of its own with
//! the current Notchy's own code (nova_sys, nova_services). The numbers are read only while the tab
//! is seen, and the graphics card is not asked while the island is hidden over a full-screen app:
//! its alert could not be seen. It is asked as soon as the island is back.
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command, sync::mpsc::{Receiver, RecvTimeoutError}, time::{Duration, Instant}};

use nova_services::{netspeed, privacy};
use nova_sys::sysinfo;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Stats {
    /// bytes a second
    pub rx: f64,
    pub tx: f64,
    pub ping: Option<i64>,
    pub cpu: f32,
    pub ram: f32,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    pub stats: Option<Stats>,
    /// the graphics card's load, 0..1, and °C (NVIDIA only)
    pub gpu: Option<(f32, f32)>,
    /// percent and plugged in; None: no battery
    pub bat: Option<(i64, bool)>,
    /// percent; None: this screen has no brightness control
    pub bright: Option<i64>,
    /// the apps using the microphone, the camera
    pub used: [Vec<String>; 2],
    /// the bars on their way: CPU, graphics card, memory, battery
    pub bars: [f32; 4],
    pub boost: Boost,
    /// seconds since its press, and since its end: its picture moves
    pub pull: Option<(f32, Option<f32>)>,
}
/// The Memory card's button: its press on the way, or what it did, for a moment.
#[derive(Clone, Default, Debug, PartialEq)]
pub enum Boost {
    #[default]
    Idle,
    Busy,
    /// the memory in use before it, 0..1, and what to say
    Done { was: f32, said: String },
}

pub enum Told {
    Stats(Stats),
    Gpu(f32, f32),
    Used([Vec<String>; 2]),
}

/// "2.5 MB/s" (system-cc.js rate)
pub fn rate(b: f64) -> String {
    match b {
        b if b < 50.0 => "0 KB/s".into(),
        b if b < 1e4 => format!("{:.1} KB/s", b / 1e3),
        b if b < 1e6 => format!("{} KB/s", (b / 1e3).round()),
        b if b < 1e7 => format!("{:.1} MB/s", b / 1e6),
        b => format!("{} MB/s", (b / 1e6).round()),
    }
}

/// "47, 3": °C and percent
fn parse_gpu(out: &str) -> Option<(f32, f32)> {
    let (temp, load) = out.lines().next()?.split_once(',')?;
    Some((load.trim().parse::<f32>().ok()? / 100.0, temp.trim().parse().ok()?))
}

/// The graphics card is off to save power, as a laptop's is most of the time. Asking for its heat would
/// turn it on for seconds, and one that is off is not hot.
fn asleep() -> bool {
    use windows::{core::{w, PCWSTR}, Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::DEVPKEY_Device_PowerData}, System::Power::CM_POWER_DATA}};
    const DISPLAY: PCWSTR = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");
    const FLAGS: u32 = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    unsafe {
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, DISPLAY, FLAGS) != CR_SUCCESS {
            return false;
        }
        let mut l = vec![0u16; n as usize];
        if CM_Get_Device_ID_ListW(DISPLAY, &mut l, FLAGS) != CR_SUCCESS {
            return false;
        }
        let states: Vec<i32> = l.split(|c| *c == 0).filter(|id| String::from_utf16_lossy(id).starts_with(r"PCI\VEN_10DE")).filter_map(|id| {
            let id: Vec<u16> = id.iter().copied().chain([0]).collect();
            let (mut dev, mut ty, mut p, mut size) = (0, Default::default(), CM_POWER_DATA::default(), std::mem::size_of::<CM_POWER_DATA>() as u32);
            let ok = CM_Locate_DevNodeW(&mut dev, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS && CM_Get_DevNode_PropertyW(dev, &DEVPKEY_Device_PowerData, &mut ty, Some(&mut p as *mut _ as *mut u8), &mut size, 0) == CR_SUCCESS;
            ok.then_some(p.PD_MostRecentPowerState.0)
        }).collect();
        // 4: PowerDeviceD3
        !states.is_empty() && states.iter().all(|s| *s == 4)
    }
}

struct Counted {
    at: Instant,
    net: (u64, u64),
    cpu: (u64, u64),
}
impl Counted {
    fn now() -> Counted {
        Counted { at: Instant::now(), net: netspeed::counters(), cpu: sysinfo::cpu_times() }
    }
    fn since(&self, was: &Counted, ping: Option<i64>) -> Stats {
        let secs = (self.at - was.at).as_secs_f64().max(0.001);
        let speed = |now: u64, was: u64| (now.saturating_sub(was) as f64 / secs).round();
        let all = self.cpu.1.saturating_sub(was.cpu.1);
        let (total, free) = sysinfo::memory();
        Stats { rx: speed(self.net.0, was.net.0), tx: speed(self.net.1, was.net.1), ping, cpu: if all > 0 { 1.0 - self.cpu.0.saturating_sub(was.cpu.0) as f32 / all as f32 } else { 0.0 }, ram: ((total - free) / total) as f32 }
    }
}

/// The weather's icon (views/system.js wxKind).
pub fn sky(code: i64, day: bool) -> &'static [&'static str] {
    const TOP: &str = "M4 14.9A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.24";
    match code {
        0 if day => &["M16 12a4 4 0 1 1-8 0a4 4 0 1 1 8 0Z", "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4"],
        0 => &["M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"],
        1 | 2 if day => &["M12 2v2M4.9 4.9l1.4 1.4M20 12h2M19.1 4.9l-1.4 1.4M15.95 12.65a4 4 0 0 0-5.93-4.13", "M13 22H7a5 5 0 1 1 4.9-6H13a3 3 0 0 1 0 6Z"],
        1..=3 => &["M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"],
        45 | 48 => &[TOP, "M16 17H7M17 21H9"],
        71..=77 | 85 | 86 => &[TOP, "M8 15h.01M8 19h.01M12 17h.01M12 21h.01M16 15h.01M16 19h.01"],
        95.. => &["M6 16.33A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 .5 8.97", "m13 12-3 5h4l-3 5"],
        _ => &[TOP, "M16 14v6M8 14v6M12 16v6"],
    }
}

/// `seen`: the tab is open, the island is hidden over a full-screen app, the numbers are on the closed island. Ends when the other end is gone.
pub fn work(seen: Receiver<(bool, bool, bool)>, dots: &std::sync::atomic::AtomicBool, tell: impl Fn(Told)) {
    const EVERY: Duration = Duration::from_secs(2);
    let smi = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\nvidia-smi.exe");
    let has_gpu = smi.exists();
    let (mut open, mut full, mut side) = (false, true, false);
    let mut used = Default::default();
    let changes = privacy::Changes::new();
    let mut was: Option<Counted> = None;
    let (mut pinged, mut gpu_at): (Option<Instant>, Option<Instant>) = (None, None);
    let due = |at: Option<Instant>, every: u64| at.is_none_or(|t| t.elapsed() >= Duration::from_secs(every));
    loop {
        if dots.load(std::sync::atomic::Ordering::Relaxed) && changes.any() {
            let now = [privacy::query("microphone"), privacy::query("webcam")];
            if now != used {
                used = now.clone();
                tell(Told::Used(now));
            }
        }
        if open || side {
            let now = Counted::now();
            if let Some(was) = &was {
                let ping = netspeed::PING_MS.load(std::sync::atomic::Ordering::Relaxed);
                tell(Told::Stats(now.since(was, (ping >= 0).then_some(ping))));
            }
            was = Some(now);
        }
        // closed, only for the alert that it is hot: once a minute is enough
        if has_gpu && !full && due(gpu_at, if open { 10 } else { 60 }) && (open || gpu_at.is_none() || !asleep()) {
            gpu_at = Some(Instant::now());
            let out = Command::new(&smi).args(["--query-gpu=temperature.gpu,utilization.gpu", "--format=csv,noheader,nounits"]).creation_flags(0x0800_0000).output();
            if let Some((load, temp)) = out.ok().and_then(|o| parse_gpu(&String::from_utf8_lossy(&o.stdout))) {
                tell(Told::Gpu(load, temp));
            }
        }
        if open && due(pinged, 10) {
            netspeed::ping_now();
            pinged = Some(Instant::now());
        }
        match seen.recv_timeout(EVERY) {
            Ok(s) => {
                let opened = (s.0 || s.2) && !(open || side);
                (open, full, side) = s;
                if opened {
                    // the first numbers after a quarter of a second
                    was = Some(Counted::now());
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_like_the_page() {
        assert_eq!([20.0, 1500.0, 250e3, 2.5e6, 45e6].map(rate), ["0 KB/s", "1.5 KB/s", "250 KB/s", "2.5 MB/s", "45 MB/s"]);
        assert_eq!(parse_gpu("47, 3\r\n"), Some((0.03, 47.0)));
        assert!(parse_gpu("").is_none() && parse_gpu("[N/A], 3").is_none());
    }
}
