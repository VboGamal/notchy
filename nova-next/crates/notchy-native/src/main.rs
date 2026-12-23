//! Notchy without a browser inside: the same look, drawn by the app itself.
//!   --shots <ref/out> <out>   draws each reference state and says how far it is from the page's
//!   --hidden [<film dir>]     runs without showing itself; each moving frame is saved there
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod blur;
mod card;
mod grab;
mod leveldb;
mod lists;
mod motion;
mod paint;
mod prayer;
mod scene;
mod shots;
mod song;
mod sound;
mod system;
mod text;
mod timer;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    match args.get(1).map(String::as_str) {
        Some("--shots") => shots::run(&args[2], &args[3]).expect("shots"),
        a => app::run(app::Trial { hidden: a == Some("--hidden"), film: args.get(2).cloned() }).expect("the island"),
    }
}