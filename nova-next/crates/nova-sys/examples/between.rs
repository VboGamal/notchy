//! What Windows says of the song while it changes, and how long it takes to say it. Only reads.
use std::time::{Duration, Instant};

fn main() {
    let mgr = nova_sys::media::manager();
    let (began, mut was) = (Instant::now(), String::new());
    let long: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(600);
    while began.elapsed() < Duration::from_secs(long) {
        let t = Instant::now();
        let n = mgr.as_ref().and_then(|m| m.GetSessions().ok()).and_then(|s| s.Size().ok()).unwrap_or(0);
        let now = match nova_sys::media::current(mgr.as_ref()) {
            None => format!("sessions {n}, none"),
            Some(s) => {
                let i = nova_sys::media::info(&s);
                let state = s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).map(|p| p.0).unwrap_or(-1);
                format!("sessions {n}, app {}, state {state}, words {}, title #{}, dur {:.0}, cover {}", i.app, i.props.is_some(), i.title.chars().map(|c| c as u32).sum::<u32>(), i.dur, i.props.as_ref().is_some_and(|p| p.Thumbnail().is_ok()))
            }
        };
        let took = t.elapsed().as_millis();
        if now != was || took > 200 {
            println!("{:>8.2} took {took} ms: {now}", began.elapsed().as_secs_f32());
            was = now;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}