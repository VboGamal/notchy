//! Notchy without a browser inside: the same look, drawn by the app itself.
//!   --shots <ref/out> <out>   draws each reference state and says how far it is from the page's
mod blur;
mod paint;
mod scene;
mod shots;
mod text;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    if args.get(1).map(String::as_str) == Some("--shots") {
        shots::run(&args[2], &args[3]).expect("shots");
    }
}
