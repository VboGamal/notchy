// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Notchy without a browser inside: the same look, drawn by the app itself.
//!   --shots <ref/out> <out>   draws each reference state and says how far it is from the page's
//!   --settings <window> <dir> the Settings window of the island whose window that is
//!   --mini <id> <s> <title> <dir> the mini player with that video
//!   --record <file> [<l,t,r,b> <sound> <mic>]  the screen's part to an mp4, until its input ends
//!   --pick                    asks which files, and writes their paths
//!   --hidden [<film dir>]     runs without showing itself; each moving frame is saved there
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "../../nova-app/src/adhan.rs"]
mod adhan;
mod ai;
mod closed;
mod egypt;
mod feedback;
mod fx;
mod game;
mod app;
mod area;
#[path = "../../nova-app/src/banners.rs"]
mod banners;
mod blur;
mod boost;
mod call;
mod card;
#[path = "../../nova-app/src/files.rs"]
#[allow(dead_code)]
mod files;
mod grab;
mod inbox;
mod leveldb;
mod lists;
mod lineup;
mod match_alerts;
mod matches;
mod mini;
mod motion;
mod names;
mod paint;
mod phone;
mod prayer;
mod qr;
mod record;
mod scene;
mod settings;
mod shots;
mod song;
mod sound;
mod startup;
mod system;
mod text;
mod theme;
mod timer;
mod tray;
mod update;

/// The app's own folder, once the island or Settings has started in it.
static FOLDER: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
fn data_dir() -> std::path::PathBuf {
    FOLDER.get().cloned().unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    use windows::Win32::System::Com::*;
    // a start that fails must not be silent: the app would just be gone
    let (start, seen) = (std::time::Instant::now(), matches!(args.get(1).map(String::as_str), None | Some("--updated" | "--settings")) && args.len() < 5);
    std::panic::set_hook(Box::new(move |why| fail(&why.to_string(), seen && start.elapsed().as_secs() < 60)));
    let page = args.get(1).is_some_and(|a| a == "--settings" || a == "--mini" || a == "--pick");
    unsafe {
        let _ = CoInitializeEx(None, if page { COINIT_APARTMENTTHREADED } else { COINIT_MULTITHREADED });
    }
    match args.get(1).map(String::as_str) {
        Some("--shots") => shots::run(&args[2], &args[3]).expect("shots"),
        Some("--record") => {
            record::run(&args[2..]).expect("the recorder");
            // the file is finished: not a second more for the drivers to leave
            end();
        }
        Some("--pick") => {
            for f in phone::pick().unwrap_or_default() {
                println!("{f}");
            }
            end();
        }
        Some("--settings") => settings::run(args[2].parse().expect("a window"), args[3].clone().into()).expect("settings"),
        Some("--mini") if !cfg!(feature = "store") => mini::run(&args[2], args[3].parse().unwrap_or(0.0), &args[4], args[5].clone().into()).expect("the mini player"),
        // the version before made way: once it is gone, this one is the notch
        Some("--updated") => {
            app::wait_for(args[2].parse().unwrap_or(0));
            // only when the file's name changed with the version: a new file that writes itself into the
            // startup list for nothing is what Defender takes for malware
            if args.get(3).is_some_and(|a| a == "1") && !startup::on() {
                startup::set(true);
            }
            app::run(app::Trial { hidden: args.len() > 4, film: args.get(4).cloned() }).expect("the island");
            end();
        }
        a => {
            app::run(app::Trial { hidden: a == Some("--hidden"), film: args.get(2).cloned() }).expect("the island");
            // all is saved and put back by now; at once, because what the desktop's widgets drew with
            // (a thread's own, freed while Windows takes the DLLs down) made a normal exit crash
            end();
        }
    }
}

/// Why it ended: to error.txt in the app's folder, and on the screen if it had only just started.
fn fail(why: &str, show: bool) {
    use windows::{core::{w, HSTRING}, Win32::UI::WindowsAndMessaging::*};
    let build = nova_sys::taskbar::windows_build();
    let text = format!("Notchy couldn't open on this computer.\n\n{why}\n\nNotchy {}, Windows build {build}\nA picture of this message helps to fix it: github.com/VboGamal/notchy/issues", env!("CARGO_PKG_VERSION"));
    eprintln!("{why}");
    if let Some(dir) = FOLDER.get() {
        let _ = std::fs::write(dir.join("error.txt"), &text);
    }
    // on a thread of its own: this one may be in the middle of anything. Not while Windows shuts down.
    if show && unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } == 0 {
        let _ = std::thread::spawn(move || unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Notchy"), MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND) }).join();
    }
}

fn end() {
    use windows::Win32::System::Threading::*;
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
}
