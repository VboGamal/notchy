//! Notchy without a browser inside: the same look, drawn by the app itself.
//!   --shots <ref/out> <out>   draws each reference state and says how far it is from the page's
//!   --settings <window> <dir> the Settings window of the island whose window that is
//!   --mini <id> <s> <title> <dir> the mini player with that video
//!   --hidden [<film dir>]     runs without showing itself; each moving frame is saved there
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
#[path = "../../nova-app/src/banners.rs"]
mod banners;
mod blur;
mod card;
mod grab;
mod leveldb;
mod lists;
mod mini;
mod motion;
mod paint;
mod prayer;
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    use windows::Win32::System::Com::*;
    let page = args.get(1).is_some_and(|a| a == "--settings" || a == "--mini");
    unsafe {
        let _ = CoInitializeEx(None, if page { COINIT_APARTMENTTHREADED } else { COINIT_MULTITHREADED });
    }
    match args.get(1).map(String::as_str) {
        Some("--shots") => shots::run(&args[2], &args[3]).expect("shots"),
        Some("--settings") => settings::run(args[2].parse().expect("a window"), args[3].clone().into()).expect("settings"),
        Some("--mini") => mini::run(&args[2], args[3].parse().unwrap_or(0.0), &args[4], args[5].clone().into()).expect("the mini player"),
        a => app::run(app::Trial { hidden: a == Some("--hidden"), film: args.get(2).cloned() }).expect("the island"),
    }
}