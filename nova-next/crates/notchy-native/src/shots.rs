// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The same states as ref/ref.mjs, drawn here, against the page's own pictures.
use windows::{core::Result, Win32::Foundation::RECT};

use crate::{blur, card::{self, Card, Kind}, paint::*, prayer::{Row, State, View}, lists, scene::*, sound, system, timer::{self, Chip, Phase}};

const K: f32 = 1.25;
// the page's own widths, which its pictures have
const IDLE: (f32, f32, f32) = (150.0, 30.0, 12.0);
const COMPACT: (f32, f32, f32) = (170.0, 30.0, 12.0);

pub fn still(size: (f32, f32, f32)) -> Frame {
    Frame { pose: Pose::Top, cx: 320.0, w: size.0, h: size.1, r: size.2, is_line: false, shadow: 0.0, tint: 0.0, look: Look::Closed, carded: 0.0, glow: 0.0, info: Layer::OUT, compact: Layer::OUT, toast: Layer::OUT, card: Layer::OUT, open: Layer::OUT, peek: Layer::OUT, tabs: tab_looks(0), thumb: (3.0, 86.0), view: 1.0, left: Some(1.0), art: 1.0, art_glow: 1.0, wave: Some(0.0), gear: 0.0, solid: false, mark: false, dots: Dots::None, dot: 1.0, party: None, outer: 1.0, inner: 1.0, whole: false }
}
fn opened(glow: f32) -> Frame {
    Frame { shadow: 1.0, tint: 1.0, look: Look::Open, glow, open: Layer::IN, ..still(OPEN) }
}

/// The Prayer tab as ref.mjs sets it up.
/// An app's icon, made up: one colour.
#[cfg(test)]
fn square(side: usize, [b, g, r]: [u8; 3]) -> Pixels {
    Pixels { w: side, h: side, px: [b, g, r, 255].repeat(side * side) }
}
/// Every tool of the upright panel, made-up content, each with all of its buttons.
#[cfg(test)]
pub fn tall_states() -> Vec<(&'static str, Facts)> {
    use crate::matches::Matches;
    const NOW: f64 = 1.8e12;
    let mut g = Matches::default();
    g.made_up(NOW, 2);
    let play = |g: &Matches| g.view(NOW, "Africa/Cairo");
    let none = Facts { tall: Some(Default::default()), time: "9:41 PM".into(), temp: Some("17°".into()), vol: 0.6, alerts: true, matches: play(&g), inbox: Some(Default::default()), ..Default::default() };
    let song = Facts { has: true, title: "Night Drive".into(), artist: "The Lanterns".into(), playing: true, pos: 83.0, dur: 200.0, ..none.clone() };
    let mut all = vec![("media", song.clone()), ("media-browser", Facts { browser: true, lyric: Some("City lights are calling me home".into()), title: "A song whose name is much longer than the panel".into(), playing: false, ..song.clone() }), ("media-none", none.clone())];
    let mut tab = |name, tab: usize, f: Facts| all.push((name, Facts { tab, ..f }));
    let asr = View { foot: "Cairo".into(), ..day("العصر", "2:13:00", "اليوم 2:43 PM", 3) };
    tab("prayer", 1, Facts { prayer: Some(asr.clone()), ..none.clone() });
    let rows = asr.rows.iter().enumerate().map(|(i, r)| Row { iftar: i == 4, ..r.clone() }).collect();
    tab("prayer-ramadan", 1, Facts { prayer: Some(View { ramadan: Some("رمضان 12 · باقي على الإفطار 2:13:00".into()), rows, ..asr }), ..none.clone() });
    let chip = |name: &str, big: &str, own| Chip { name: name.into(), big: big.into(), after: " days", own, ..Default::default() };
    let timer = timer::View { total: 1500.0, left: 1031.0, part: 0.687, running: true, phase: Some(Phase::Focus), chips: vec![chip("Ramadan", "47", None), chip("عيد ميلاد سارة", "23", Some(0)), chip("The last exam of the year", "68", Some(1)), chip("Trip", "90", Some(2))], ..Default::default() };
    tab("timer", 2, Facts { timer: timer.clone(), ..none.clone() });
    tab("timer-none", 2, none.clone());
    let mut form = timer::Form { open: true, date: [1, 24, 2027], ..Default::default() };
    form.name.insert("Holiday", 30);
    tab("timer-form", 2, Facts { timer: timer::View { form, ..timer }, lists: lists::View { typing: true, caret: true, ..Default::default() }, ..none.clone() });
    let app = |name: &str, vol: f32| sound::App { name: name.into(), vol, ..Default::default() };
    let device = |name: &str, on| sound::Device { name: name.into(), on, ..Default::default() };
    let devices = [vec![device("Speakers (Realtek High Definition Audio)", true), device("Headphones", false)], vec![device("Microphone", true)]];
    let heard = sound::View { devices, apps: vec![app("Browser", 0.8), app("Music", 0.35), app("Game", 0.6)], ..Default::default() };
    tab("sound", 3, Facts { sound: heard.clone(), ..none.clone() });
    let many = (0..7).map(|i| app(&format!("App {i}"), 1.0 - i as f32 / 8.0)).collect();
    tab("sound-many", 3, Facts { mic_off: true, sound: sound::View { apps: many, scroll: 20.0, ..heard.clone() }, ..none.clone() });
    tab("sound-menu", 3, Facts { sound: sound::View { menu: Some(0), ..heard }, ..none.clone() });
    let sys = system::View { stats: Some(system::Stats { rx: 2.5e6, tx: 150e3, ping: Some(42), cpu: 0.23, ram: 0.61 }), gpu: Some((0.12, 54.0)), bat: Some((76, true)), bright: Some(60), bars: [0.23, 0.12, 0.61, 0.76], ..Default::default() };
    tab("system", 4, Facts { sys: sys.clone(), ..none.clone() });
    tab("system-used", 4, Facts { sys: system::View { gpu: None, used: [vec!["Zoom".into()], vec!["Zoom".into()]], ..sys }, ..none.clone() });
    let notes = ["Buy a cable for the monitor", "اشتري هدية يوم الجمعة", "Water the plants, and ask the neighbour to do it while we are away for the holiday next month", "Call the bank", "One more"].map(String::from).to_vec();
    tab("notes", 5, Facts { lists: lists::View { notes, ..Default::default() }, ..none.clone() });
    tab("notes-none", 5, none.clone());
    let clip = |text: &str, phone, long| lists::Clip { text: text.into(), phone, long, ..Default::default() };
    let clips = lists::View { clips: vec![clip("IMG_2041.jpg", Some(lists::Kind::Photo), false), clip(&"A long text that was copied from a page, with much more of it than a row can hold. ".repeat(12), None, true), clip("https://example.com/recipe", None, false), clip("أشوفك الساعة سبعة عند المحطة", Some(lists::Kind::Text), false), clip("last", None, false)], ..Default::default() };
    tab("clips", 6, Facts { lists: clips.clone(), ..none.clone() });
    let missed = vec![("WhatsApp".to_string(), "Sara: see you at seven".to_string()), ("Mail".into(), "Weekly report: the numbers are ready and wait for you".into())];
    tab("clips-missed", 6, Facts { lists: lists::View { missed: missed.clone(), ..clips.clone() }, ..none.clone() });
    tab("clips-missed-open", 6, Facts { lists: lists::View { missed, missed_open: true, ..clips.clone() }, ..none.clone() });
    let text = clips.clips[1].text.clone();
    tab("clips-whole", 6, Facts { lists: lists::View { full: Some(lists::Full { at: 1, chars: text.len(), text, ..Default::default() }), ..clips }, ..none.clone() });
    tab("matches", MATCHES, none.clone());
    let mut full = play(&g).unwrap();
    full.rows.extend((0..6).map(|i| crate::matches::Row { of: crate::matches::Match { id: format!("r{i}"), stage: [crate::matches::Stage::Soon, crate::matches::Stage::Over][i % 2], ..full.big.clone() }, day: "Friday".into(), hour: "10:00 PM".into(), opens: true, bell: i < 3, ours: true, ..Default::default() }).collect::<Vec<_>>());
    tab("matches-full", MATCHES, Facts { matches: Some(full), ..none.clone() });
    g.press(1);
    let mut table = play(&g).unwrap();
    tab("table", MATCHES, Facts { matches: Some(table.clone()), ..none.clone() });
    if let Some(t) = &mut table.table {
        (t.many, t.choose) = (true, Some(vec!["Premier League", "LALIGA", "Serie A", "Egyptian League", "World Cup"]));
    }
    tab("leagues", MATCHES, Facts { matches: Some(table), ..none.clone() });
    g.press(0);
    let v = play(&g).unwrap();
    g.open(&v, 0);
    g.made_up(NOW, 2);
    tab("events", MATCHES, Facts { matches: play(&g), ..none.clone() });
    g.turn(false);
    tab("lineups", MATCHES, Facts { matches: play(&g), ..none.clone() });
    let mut inbox = crate::inbox::View::default();
    for (i, (app, title, body, rgb)) in [("Mail", "Weekly report", "The numbers are ready, and somebody has to look at them before the meeting on Monday morning", [47, 127, 224]), ("Chat", "Omar", "الماتش الساعة كام؟", [102, 115, 240]), ("WhatsApp", "Sara", "See you at seven", [37, 211, 102]), ("WhatsApp", "Mona", "Call me when you can", [37, 211, 102]), ("Chat", "Omar", "Now?", [102, 115, 240])].into_iter().enumerate() {
        inbox.add(&serde_json::json!({ "id": i, "app": app, "title": title, "body": body, "rgb": rgb }), NOW + i as f64 * 6e5);
    }
    inbox.tell(NOW + 24e5);
    tab("alerts", ALERTS, Facts { inbox: Some(inbox), ..none.clone() });
    tab("alerts-none", ALERTS, none);
    all
}
fn day(name: &'static str, left: &str, at: &str, next: usize) -> View {
    let names = ["الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];
    let times = ["5:16 AM", "6:48 AM", "11:54 AM", "2:43 PM", "5:01 PM", "6:24 PM"];
    let rows = (0..6).map(|i| Row { name: names[i].into(), iftar: false, time: times[i].into(), state: if i < next { State::Past } else if i == next { State::Next } else { State::Later } });
    View { name, left: left.into(), at: at.into(), hijri: "14 رجب 1448".into(), ramadan: None, rows: rows.collect(), foot: "Giza · Egyptian General Authority of Survey".into() }
}

pub fn run(refs: &str, out: &str) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let kit = Kit::new(K)?;
    let s = Surface::new(&kit, (WIN_W * K) as i32, (WIN_H * K) as i32, K)?;
    let glass = blur::glass(&std::fs::read(format!("{refs}/backdrop.bgra"))?, 213, 120, 640, 360);
    let art = Art::from_bytes(&kit, &std::fs::read(format!("{refs}/art.png"))?, K)?;
    let long = "A much longer song title that cannot fit on one line of the card";
    let song = Facts { time: "9:41 PM".into(), temp: Some("17°".into()), has: true, title: "Blinding Lights".into(), artist: "The Weeknd".into(), playing: true, pos: 83.0, dur: 200.0, browser: false, lyric: None, vol: 0.4, alerts: true, ..Default::default() };
    let none = Facts { has: false, playing: false, ..song.clone() };
    let mut states: Vec<(&str, Frame, Facts, bool)> = vec![
        ("idle", Frame { info: Layer::IN, ..still(IDLE) }, none.clone(), true),
        ("compact", Frame { compact: Layer::IN, ..still(COMPACT) }, song.clone(), true),
        ("line", Frame { is_line: true, ..still(LINE) }, song.clone(), true),
        ("open-empty", opened(0.0), none.clone(), true),
        ("open-playing", opened(1.0), song.clone(), true),
        ("open-paused", Frame { art: 0.0, art_glow: 0.0, ..opened(1.0) }, Facts { playing: false, ..song.clone() }, true),
        ("open-long-noart", opened(1.0), Facts { title: long.into(), artist: "Someone".into(), browser: true, ..song.clone() }, false),
        ("open-recording", Frame { solid: true, ..opened(1.0) }, song.clone(), true),
        ("open-lyrics", opened(1.0), Facts { lyric: Some("I said, ooh, I am blinded by the lights".into()), ..song }, true),
    ];
    // the Prayer tab, its alerts and the cards
    let looks = tab_looks(1);
    let r = Rect::new(70.0, 0.0, OPEN.0, OPEN.1);
    let tab = |time: &str, v: Option<View>, alerts: bool| {
        let f = Facts { tab: 1, time: time.into(), prayer: v, alerts, ..none.clone() };
        (Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(1), ..opened(0.0) }, f)
    };
    for (name, (fr, f)) in [
        ("prayer-night", tab("9:41 PM", Some(day("الفجر", "7:35:53", "غدًا 5:17 AM", 6)), true)),
        ("prayer-day", tab("12:30 PM", Some(day("العصر", "2:13:00", "اليوم 2:43 PM", 3)), true)),
        ("prayer-ramadan", {
            let mut v = day("العصر", "2:13:00", "اليوم 2:43 PM", 3);
            v.rows[4].iftar = true;
            v.rows.insert(0, Row { name: "الإمساك".into(), iftar: false, time: "5:07 AM".into(), state: State::Past });
            (v.hijri, v.ramadan) = ("14 رمضان 1448".into(), Some("رمضان كريم · الإفطار \u{2066}5:01 PM\u{2069} · بعد \u{2066}4:31:00\u{2069}".into()));
            tab("12:30 PM", Some(v), true)
        }),
        ("prayer-off", tab("12:30 PM", Some(day("العصر", "2:13:00", "اليوم 2:43 PM", 3)), false)),
        ("prayer-loading", tab("9:41 PM", None, true)),
    ] {
        states.push((name, fr, f, true));
    }
    for (name, now, label, value) in [("toast-prayer", true, "حان الآن موعد صلاة العشاء", "6:24 PM"), ("toast-soon", false, "العصر بعد 10 دقائق", "2:43 PM")] {
        let fr = Frame { toast: Layer::IN, look: if now { Look::Alert } else { Look::Closed }, glow: now as u8 as f32, ..still(TOAST) };
        states.push((name, fr, Facts { toast: Toast { note: if now { Note::Prayer } else { Note::Soon }, label: label.into(), value: value.into(), ..Default::default() }, ..none.clone() }, true));
    }
    // the timer: minutes, seconds left, running, phase
    let looks = tab_looks(2);
    let at = |min: f32, left: f32, running: bool, phase: Option<Phase>| timer::View { total: min * 60.0, left, part: if min > 0.0 { left / (min * 60.0) } else { 0.0 }, running, phase, chips: timer::chips(&[], timer::days(2026, 12, 23)), ..Default::default() };
    let chip = |name: &str, big: &str, after, own| Chip { name: name.into(), big: big.into(), after, own, ..Default::default() };
    let mut views = vec![
        ("timer-empty", at(0.0, 0.0, false, None)),
        ("timer-ready", at(25.0, 1500.0, false, None)),
        ("timer-running", at(10.0, 437.0, true, None)),
        ("timer-paused", at(10.0, 437.0, false, None)),
        ("timer-long", at(120.0, 5400.0, true, None)),
        ("timer-focus", at(25.0, 1031.0, true, Some(Phase::Focus))),
        ("timer-break", at(5.0, 200.0, true, Some(Phase::Break))),
        ("timer-countdowns", at(0.0, 0.0, false, None)),
    ];
    views[7].1.chips = vec![chip("Ramadan", "47", " days", None), chip("امتحان الفيزياء", "Tomorrow", "", Some(0)), chip("A trip with a long name", "23", " days", Some(1)), chip("Exam", "68", " days", Some(2))];
    let form = |name: &str, date| timer::Form { open: true, name: lists::Field { text: name.into(), ..Default::default() }, date, ..Default::default() };
    views.push(("timer-form", timer::View { form: form("", [0; 3]), ..at(0.0, 0.0, false, None) }));
    views.push(("timer-form-filled", timer::View { form: form("Exam", [1, 15, 2027]), ..at(0.0, 0.0, false, None) }));
    for (name, timer) in views {
        let f = Facts { tab: 2, timer, ..none.clone() };
        states.push((name, Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(2), ..opened(0.0) }, f, true));
    }
    for (name, v) in [("compact-timer", at(120.0, 5400.0, true, None)), ("compact-focus", at(25.0, 1031.0, true, Some(Phase::Focus))), ("compact-break", at(5.0, 200.0, true, Some(Phase::Break)))] {
        states.push((name, Frame { compact: Layer::IN, ..still(COMPACT) }, Facts { timer: timer::View { notch: true, ..v }, ..none.clone() }, true));
    }
    for (name, label, value) in [("toast-done", "Timer Done", ""), ("toast-focus", "Focus 1 done", "Break 5 min")] {
        states.push((name, Frame { toast: Layer::IN, ..still(TOAST) }, Facts { toast: Toast { note: Note::Done, label: label.into(), value: value.into(), ..Default::default() }, ..none.clone() }, true));
    }
    // the Sound tab, its lists, the volume in the notch and the microphone muted
    let looks = tab_looks(3);
    let devices = |l: [&str; 2]| vec![sound::Device { name: l[0].into(), on: true, ..Default::default() }, sound::Device { name: l[1].into(), ..Default::default() }];
    let app = |name: &str, vol: f32| sound::App { name: name.into(), vol, ..Default::default() };
    let view = sound::View { devices: [devices(["Speakers (Realtek(R) Audio)", "Headphones (AirPods Pro)"]), devices(["Microphone Array (Intel Smart Sound Technology for Digital Microphones)", "Headset"])], apps: vec![app("Chrome", 0.8), app("Spotify", 0.35), app("A long app name", 0.0)], ..Default::default() };
    for (name, sound, quiet) in [
        ("sound", view.clone(), false),
        ("sound-out", sound::View { menu: Some(0), ..view.clone() }, false),
        ("sound-mic", sound::View { menu: Some(1), ..view.clone() }, false),
        ("sound-many", sound::View { apps: (1..8).map(|i| app(&format!("App {i}"), i as f32 / 7.0)).collect(), ..view.clone() }, false),
        ("sound-quiet", sound::View { apps: vec![], ..view }, true),
    ] {
        let f = Facts { tab: 3, sound, muted: quiet, mic_off: quiet, ..none.clone() };
        states.push((name, Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(3), ..opened(0.0) }, f, true));
    }
    let wide = |s: (f32, f32, f32)| (s.0 + wider(true, 1, false), s.1, s.2);
    states.push(("idle-mic", Frame { info: Layer::IN, mark: true, ..still(wide(IDLE)) }, Facts { mic_off: true, ..none.clone() }, true));
    states.push(("compact-mic", Frame { compact: Layer::IN, mark: true, ..still(wide(COMPACT)) }, Facts { mic_off: true, playing: true, has: true, ..none.clone() }, true));
    for (name, note, label, value, vol, muted) in [("toast-vol", Note::Volume, "", "80%", 0.8, false), ("toast-vol-low", Note::Volume, "", "20%", 0.2, false), ("toast-vol-mute", Note::Volume, "", "Muted", 0.4, true), ("toast-mic-on", Note::MicOn, "Microphone on", "Ctrl+Alt+K", 0.4, false), ("toast-mic-off", Note::MicOff, "Microphone muted", "Ctrl+Alt+K", 0.4, false)] {
        let toast = Toast { note, label: label.into(), value: value.into(), level: if muted { 0.0 } else { vol }, ..Default::default() };
        states.push((name, Frame { toast: Layer::IN, ..still(TOAST) }, Facts { toast, vol, muted, ..none.clone() }, true));
    }
    // the other alerts, other apps' notifications and the next song's banner
    let alert = |note, label: &str, value: &str| Toast { note, label: label.into(), value: value.into(), ..Default::default() };
    for (name, toast) in [
        ("toast-charging", Toast { level: 0.76, ..alert(Note::Charging, "Charging", "76%") }),
        ("toast-battery", Toast { level: 0.55, ..alert(Note::Battery, "On Battery", "55%") }),
        ("toast-low", Toast { level: 0.2, ..alert(Note::Low, "Low Battery", "20%") }),
        ("toast-kbd", alert(Note::Keys, "العربية", "ع")),
        ("toast-kbd-en", alert(Note::Keys, "English", "EN")),
        ("toast-caps", alert(Note::Caps, "Caps Lock", "On")),
        ("toast-caps-off", alert(Note::CapsOff, "Caps Lock", "Off")),
        ("toast-net-off", alert(Note::NetOff, "Internet lost", "")),
        ("toast-net-slow", alert(Note::NetOff, "Internet is slow", "245 ms")),
        ("toast-net-on", alert(Note::NetOn, "Back online", "after 3 min")),
        ("toast-url", alert(Note::Link, "example.com", "Open")),
        ("toast-color", Toast { color: css_color("#ff7a59"), ..alert(Note::Color, "#ff7a59", "") }),
        ("toast-meet", alert(Note::Meet, "Design review", "in 10 min")),
        ("toast-meet-now", alert(Note::MeetNow, "Design review", "Join")),
        ("toast-math", alert(Note::Math, "12*4+1 =", "49")),
        ("toast-text", alert(Note::Words, "1,250 words", "7,400 chars")),
        ("toast-shot", alert(Note::Shot, "Screenshot copied", "")),
    ] {
        let lost = toast.lost();
        states.push((name, Frame { toast: Layer::IN, look: if lost { Look::Lost } else { Look::Closed }, glow: lost as u8 as f32, ..still(toast.room()) }, Facts { toast, ..none.clone() }, true));
    }
    let song = Facts { app: "Spotify".into(), has: true, playing: true, ..none.clone() };
    states.push(("peek", Frame { shadow: 1.0, tint: 1.0, look: Look::Open, glow: 1.0, peek: Layer::IN, ..still(PEEK) }, song, true));
    let looks = tab_looks(6);
    let clip = |text: &str, pinned: bool| lists::Clip { text: text.into(), pinned, ..Default::default() };
    let missed = vec![("Outlook".into(), "Weekly report: The numbers for this week are ready for you to read before the meeting".into()), ("WhatsApp".into(), "Sara: See you at seven".into())];
    for (name, open) in [("clip-missed", false), ("clip-missed-open", true)] {
        let lists = lists::View { clips: vec![clip("Pinned address, 12 Main Street", true), clip("Call the bank", false), clip("Room 12", false), clip("Milk and bread", false)], missed: missed.clone(), missed_open: open, ..Default::default() };
        let f = Facts { tab: 6, lists, ..none.clone() };
        states.push((name, Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(6), ..opened(0.0) }, f, true));
    }
    // the System tab, and the dots of the microphone and camera in use
    let looks = tab_looks(4);
    let zoom = |mic: bool, cam: bool| [mic, cam].map(|on| if on { vec!["Zoom".to_string()] } else { vec![] });
    let stats = |cpu, ram, rx, tx, ping| Some(system::Stats { rx, tx, ping, cpu, ram });
    let usual = system::View { stats: stats(0.23, 0.61, 2.5e6, 1500.0, Some(42)), gpu: Some((0.12, 54.0)), bat: Some((76, true)), bright: Some(60), bars: [0.23, 0.12, 0.61, 0.76], ..Default::default() };
    for (name, sys) in [
        ("system", usual.clone()),
        ("system-busy", system::View { stats: stats(0.95, 0.78, 45e6, 250e3, Some(180)), gpu: Some((0.99, 88.0)), bat: Some((76, false)), bright: Some(100), used: zoom(true, false), bars: [0.95, 0.99, 0.78, 0.76], ..Default::default() }),
        ("system-plain", system::View { stats: stats(0.05, 0.5, 20.0, 20.0, None), bat: Some((76, false)), used: [vec!["Zoom".into()], vec!["Camera".into()]], bars: [0.05, 0.0, 0.5, 0.76], ..Default::default() }),
    ] {
        let f = Facts { tab: 4, sys, ..none.clone() };
        states.push((name, Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(4), dots: Dots::Open, ..opened(0.0) }, f, true));
    }
    for (name, note, label, value, level, used) in [("toast-hot", Note::Hot, "The graphics card is hot: 88°C", "99%", 0.0, zoom(false, false)), ("toast-bright", Note::Bright, "", "70%", 0.7, zoom(false, false)), ("toast-mic-used", Note::MicUsed, "Zoom is using the microphone", "", 0.0, zoom(true, false)), ("toast-cam-used", Note::CamUsed, "Zoom is using the camera", "", 0.0, zoom(false, true))] {
        let toast = Toast { note, label: label.into(), value: value.into(), level, ..Default::default() };
        states.push((name, Frame { toast: Layer::IN, dots: Dots::Toast, ..still(TOAST) }, Facts { toast, sys: system::View { used, ..Default::default() }, ..none.clone() }, true));
    }
    for (name, idle, mic_off) in [("idle-used", true, false), ("idle-used-mic", true, true), ("compact-used", false, false), ("compact-used-mic", false, true)] {
        let size = if idle { IDLE } else { COMPACT };
        let on = |b: bool| if b { Layer::IN } else { Layer::OUT };
        let f = Facts { mic_off, playing: !idle, has: !idle, sys: system::View { used: zoom(true, true), ..Default::default() }, ..none.clone() };
        states.push((name, Frame { info: on(idle), compact: on(!idle), mark: mic_off, dots: Dots::Closed, ..still((size.0 + wider(idle, mic_off as u8, true), size.1, size.2)) }, f, true));
    }
    // the Notes and Clipboard tabs
    let words = ["Buy the cable for the monitor", "اشتري هدية يوم الجمعة", "A longer note that does not fit in one line of the island, so it ends with three dots", "Call the bank", "Room 12"].map(String::from);
    let clip = |text: &str, pinned, long| lists::Clip { text: text.into(), pinned, long, phone: None };
    let clips = vec![clip("Pinned address, 12 Main Street", true, false), clip(&words[2], false, false), clip("First line Second line Third line", false, true), clip(&words[1], false, false)];
    let full = lists::Full { at: 2, text: "First line\nSecond line\nThird line".into(), chars: 33, ..Default::default() };
    for (name, tab, lists) in [
        ("notes-empty", 5, lists::View::default()),
        ("notes", 5, lists::View { notes: words.to_vec(), ..Default::default() }),
        ("notes-typing", 5, lists::View { notes: words.to_vec(), write: lists::Field { text: "Milk and bread".into(), at: 14, from: 14 }, typing: true, ..Default::default() }),
        ("clip-empty", 6, lists::View::default()),
        ("clip", 6, lists::View { clips: clips.clone(), ..Default::default() }),
        ("clip-full", 6, lists::View { clips: clips.clone(), full: Some(full), ..Default::default() }),
    ] {
        let looks = tab_looks(tab);
        let f = Facts { tab, lists, ..none.clone() };
        states.push((name, Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(tab), ..opened(0.0) }, f, true));
    }
    let mut cards = std::collections::HashMap::new();
    for (kind, short, long) in [(Kind::Ayah, "card-ayah-short", "card-ayah-long"), (Kind::Dhikr, "card-dhikr-short", "card-dhikr-long"), (Kind::Dua, "card-dua-short", "card-dua-long")] {
        let all: Vec<_> = card::items().into_iter().filter(|i| i.kind == kind).collect();
        let longest = all.iter().rev().max_by_key(|i| i.text.encode_utf16().count()).unwrap().clone();
        let other = |has: &str| card::items().into_iter().find(|i| i.text.contains(has)).unwrap();
        let more = [("card-other-1", other("ﷺ")), ("card-other-2", other("آت"))];
        for (name, item) in [(short, all[0].clone()), (long, longest)].into_iter().chain(more.into_iter().filter(|_| kind == Kind::Dua)) {
            let t = std::time::Instant::now();
            let made = Card::new(&kit, item, K, 0.0)?;
            println!("{name:<16} {:.0} px high, laid out in {:.1} ms", made.h, t.elapsed().as_secs_f32() * 1000.0);
            let fr = Frame { shadow: 1.0, tint: 1.0, look: Look::Card, carded: 1.0, glow: 1.0, card: Layer::IN, ..still((card::WIDTH, made.h, CARD_R)) };
            cards.insert(name, made);
            states.push((name, fr, none.clone(), true));
        }
    }
    if std::env::var("NT_WIDTHS").is_ok() {
        for (t, f, want) in [("Media", font(14.0, 600), 39.344), ("Blinding Lights", Font { spacing: -0.16, ..font(16.0, 600) }, 104.406), ("The Weeknd", font(12.5, 400), 67.203), ("9:41 PM", Font { tabular: true, ..font(14.0, 600) }, 50.719), ("-1:57", Font { tabular: true, ..font(12.0, 500) }, 27.469), ("17°", font(13.0, 600), 17.219)] {
            println!("{t:<16} {:>8.3} page {want:>8.3}", kit.measure(t, f));
        }
    }
    // lower on the screen, and on its sides
    let low = |f: Frame| Frame { pose: Pose::Low, ..f };
    let side = |pose, f: Frame| Frame { pose, ..f };
    let beside = Facts { side: Side { day: "23 Wed".into(), sky: Some(system::sky(1, false)), load: Some((0.12, 0.57)), next: Some(("الفجر".into(), "7:36".into())) }, ..none.clone() };
    let bare = Facts { artist: "The Weeknd".into(), playing: true, has: true, ..none.clone() };
    let said = |note, value: &str, level| Facts { toast: Toast { note, value: value.into(), level, ..Default::default() }, vol: 0.4, ..bare.clone() };
    states.extend([
        ("float-idle", low(Frame { info: Layer::IN, ..still(IDLE) }), none.clone(), true),
        ("float-open", low(opened(1.0)), bare.clone(), true),
        ("side-idle", side(Pose::Left, Frame { info: Layer::IN, ..still(SIDE_IDLE) }), beside.clone(), true),
        ("side-idle-right", side(Pose::Right, Frame { info: Layer::IN, ..still(SIDE_IDLE) }), beside, true),
        ("side-compact", side(Pose::Right, Frame { compact: Layer::IN, ..still(SIDE_COMPACT) }), bare.clone(), true),
        ("side-open", side(Pose::Right, opened(1.0)), bare.clone(), true),
        ("side-vol", side(Pose::Right, Frame { toast: Layer::IN, ..still(SIDE_TOAST) }), said(Note::Volume, "40%", 0.4), true),
        ("side-prayer", side(Pose::Right, Frame { toast: Layer::IN, look: Look::Alert, glow: 1.0, ..still(SIDE_TOAST) }), said(Note::Prayer, "6:24 PM", 0.0), true),
        ("side-timer", side(Pose::Left, Frame { compact: Layer::IN, ..still(SIDE_COMPACT) }), Facts { timer: timer::View { notch: true, ..at(120.0, 5400.0, true, None) }, ..none.clone() }, true),
    ]);
    let placeholder = Art::placeholder(&kit, &format!("{long}Chrome"), K)?;
    // a button's light drawn in its own place alone: the same as in the whole picture (thousands of them:
    // NT_LIGHTS=<part>,<parts>)
    if let Some((part, parts)) = std::env::var("NT_LIGHTS").ok().and_then(|v| v.split_once(',').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)))) {
        let (mut lights, mut off, mut whole_ms, mut own_ms) = (0, Vec::new(), 0.0, 0.0);
        for (name, fr, f, has_art) in states.iter().filter(|s| s.1.open == Layer::IN && s.1.pose == Pose::Top).skip(part).step_by(parts) {
            let mut scene = Scene::new();
            scene.set_glass(Some(glass.clone()));
            scene.set_art(if *has_art { art.clone() } else { placeholder.clone() });
            let p = Places::new(&kit, fr.rect(), f, &fr.tabs);
            s.at.set((0, 0));
            scene.draw(&kit, &s, fr, f, &Touch::default())?;
            let plain = s.pixels().to_vec();
            for i in 0..TARGETS {
                let mut t = Touch::default();
                (t.hover[i], t.press[i]) = (0.6, 0.6);
                let lit = Frame { gear: if i == Target::Settings.index() { 0.6 } else { 0.0 }, ..fr.clone() };
                let at = std::time::Instant::now();
                scene.draw(&kit, &s, &lit, f, &t)?;
                let took = at.elapsed().as_secs_f32();
                let whole = s.pixels().to_vec();
                if whole == plain {
                    continue;
                }
                s.pixels_mut().copy_from_slice(&plain);
                let at = std::time::Instant::now();
                scene.draw_in(&kit, &s, &lit, f, &t, Some(p.area(i)))?;
                (lights, whole_ms, own_ms) = (lights + 1, whole_ms + took, own_ms + at.elapsed().as_secs_f32());
                let n = whole.iter().zip(s.pixels()).filter(|(a, b)| a != b).count();
                if n > 0 {
                    off.push(format!("{name} {i}: {n}"));
                }
            }
        }
        println!("{lights} lights alone: {:.1} ms each, {:.1} in the whole picture; bytes off: {off:?}", own_ms * 1000.0 / lights as f32, whole_ms * 1000.0 / lights as f32);
        return Ok(());
    }
    println!("{:<16} {:>9} {:>6} {:>9}", "state", "mean diff", "max", "px > 16");
    for (name, frame, facts, real_art) in states {
        let mut scene = Scene::new();
        scene.set_glass(Some(glass.clone()));
        scene.set_card(cards.remove(name));
        scene.set_art(if real_art { art.clone() } else { placeholder.clone() });
        if facts.toast.note == Note::Shot {
            scene.set_pic(Some(kit.decode_square(&std::fs::read(format!("{refs}/art.png"))?, 28)?));
        }
        s.at.set(crate::app::spot_in_window(&s, &frame, 320.0, if frame.pose.side() { 180.0 } else { 8.0 }, 1.0));
        let t = std::time::Instant::now();
        scene.draw(&kit, &s, &frame, &facts, &Touch::default())?;
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        let ours = Pixels { w: s.w as usize, h: s.h as usize, px: s.pixels().to_vec() };
        kit.write_png(&format!("{out}/{name}.png"), &ours)?;
        let page = kit.read_png(&format!("{refs}/{name}.png"))?;
        assert_eq!((page.w, page.h), (ours.w, ours.h));
        // over the island and its shadow only (the empty window around it would flatter the mean)
        let (mut sum, mut n, mut max, mut far) = (0u64, 0u64, 0u8, 0u32);
        let mut heat = vec![0u8; ours.px.len()];
        for (i, (a, b)) in ours.px.chunks_exact(4).zip(page.px.chunks_exact(4)).enumerate() {
            if a[3] == 0 && b[3] == 0 {
                continue;
            }
            let d = (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap();
            sum += d as u64;
            n += 1;
            max = max.max(d);
            far += (d > 16) as u32;
            let v = d.saturating_mul(6);
            heat[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
        }
        kit.write_png(&format!("{out}/{name}.diff.png"), &Pixels { px: heat, ..ours })?;
        println!("{name:<16} {:>9.3} {max:>6} {far:>9}   {ms:.1} ms", sum as f64 / n.max(1) as f64);
    }
    // a second of the timer drawn over a still picture: the same as drawn whole
    for tab in [true, false] {
        let f = |left: f32| Facts { tab: 2, timer: timer::View { notch: !tab, ..at(10.0, left, true, None) }, ..none.clone() };
        let fr = if tab { Frame { tabs: looks, ..opened(0.0) } } else { Frame { compact: Layer::IN, ..still(COMPACT) } };
        let mut scene = Scene::new();
        scene.set_glass(Some(glass.clone()));
        let t = Touch::default();
        scene.draw(&kit, &s, &fr, &f(437.0), &t)?;
        let whole = s.pixels().to_vec();
        scene.draw(&kit, &s, &fr, &f(598.0), &t)?;
        let b = scene.timer_box(&fr, &f(0.0));
        let at = std::time::Instant::now();
        scene.draw_in(&kit, &s, &fr, &f(437.0), &t, Some(b))?;
        println!("the timer's box alone: {:.1} ms, {} bytes off", at.elapsed().as_secs_f32() * 1000.0, whole.iter().zip(s.pixels()).filter(|(a, b)| a != b).count());
    }
    // the System tab's bars put over a picture without them: as when drawn with it
    let f = |bars| Facts { tab: 4, sys: system::View { bars, ..usual.clone() }, ..none.clone() };
    let fr = Frame { tabs: tab_looks(4), ..opened(0.0) };
    let mut scene = Scene::new();
    scene.set_glass(Some(glass.clone()));
    scene.draw(&kit, &s, &fr, &f([0.3, 0.2, 0.6, 0.5]), &Touch::default())?;
    let whole = s.pixels().to_vec();
    scene.draw(&kit, &s, &Frame { wave: None, ..fr }, &f([0.3, 0.2, 0.6, 0.5]), &Touch::default())?;
    let at = std::time::Instant::now();
    scene.bars(&kit, &s, &fr, &f([0.3, 0.2, 0.6, 0.5]).sys, 0.0)?;
    println!("the bars alone: {:.2} ms, at most {} off", at.elapsed().as_secs_f32() * 1000.0, whole.iter().zip(s.pixels()).map(|(a, b)| a.abs_diff(*b)).max().unwrap());
    // the other looks: open, closed, with a song, and floating
    s.at.set((0, 0));
    for name in nova_core::features::THEMES.iter().skip(1) {
        crate::theme::set(name);
        let kit = Kit::new(K)?;
        let s = Surface::new(&kit, s.w, s.h, K)?;
        let bare = Facts { artist: "The Weeknd".into(), playing: true, has: true, title: "Blinding Lights".into(), dur: 200.0, pos: 83.0, ..none.clone() };
        let y = day("العصر", "2:13:00", "اليوم 2:43 PM", 3);
        for (what, fr, f) in [("open", opened(1.0), bare.clone()), ("idle", Frame { info: Layer::IN, pose: Pose::Low, ..still(IDLE) }, none.clone()), ("song", Frame { compact: Layer::IN, wave: Some(0.4), ..still(COMPACT) }, Facts { beat: 0.8, ..bare.clone() }), ("prayer", Frame { tabs: tab_looks(1), thumb: Places::new(&kit, r, &Facts { tab: 1, ..none.clone() }, &tab_looks(1)).thumb(1), ..opened(0.0) }, Facts { tab: 1, prayer: Some(y), ..none.clone() }), ("lyrics", opened(1.0), Facts { lyric: Some("I said, ooh, I am blinded by the lights".into()), ..bare.clone() }), ("clip", Frame { tabs: tab_looks(6), thumb: Places::new(&kit, r, &Facts { tab: 6, ..none.clone() }, &tab_looks(6)).thumb(6), ..opened(0.0) }, Facts { tab: 6, lists: lists::View { clips: clips.clone(), ..Default::default() }, ..none.clone() })] {
            // (only the moving ones have something under these)
            if matches!(what, "lyrics" | "clip") && crate::theme::now().and_then(|t| t.live).is_none() {
                continue;
            }
            let mut scene = Scene::new();
            scene.set_glass(Some(glass.clone()));
            scene.set_art(art.clone());
            if let Some(kind) = crate::theme::now().and_then(|t| t.live).filter(|_| fr.open == Layer::IN) {
                scene.stage(kind, K, fr.pose, crate::fx::Now { t: 5.04, hit: 0.75, loud: 0.6, age: 9.0, media: f.tab == 0, open: true, lower: Places::lower(&kit, &f) });
            }
            s.at.set((0, if fr.pose == Pose::Low { 12 } else { 0 }));
            scene.draw(&kit, &s, &fr, &f, &Touch::default())?;
            if scene.fx.is_some() {
                // taken apart and laid together again it is the same picture
                let whole = s.pixels().to_vec();
                let at = std::time::Instant::now();
                let over = scene.lift(&kit, &s, &fr, &f, &Touch::default())?.expect("it fits");
                let (lift, at) = (at.elapsed(), std::time::Instant::now());
                over.lay(&s, scene.fx.as_ref().unwrap());
                println!("{name} {what}: taken apart in {:.2} ms, laid in {:.2} ms, at most {} off", lift.as_secs_f32() * 1000.0, at.elapsed().as_secs_f32() * 1000.0, whole.iter().zip(s.pixels()).map(|(a, b)| a.abs_diff(*b)).max().unwrap());
            }
            if scene.fx.is_some() && f.tab == 0 {
                // a second later only its line is taken apart again: the same as all of it anew
                let mut over = scene.lift(&kit, &s, &fr, &f, &Touch::default())?.expect("it fits");
                let f = Facts { pos: 84.0, ..f.clone() };
                let b = scene.ticking(&kit, &fr, &f).expect("a song");
                let r = RECT { left: (b.x * K) as i32, top: (b.y * K) as i32, right: ((b.x + b.w) * K) as i32, bottom: ((b.y + b.h) * K) as i32 };
                let at = std::time::Instant::now();
                scene.draw_on(255.0, &kit, &s, &fr, &f, &Touch::default(), Some(b.inset(-2.0)))?;
                let white = Over::cut(&s, r);
                scene.draw_on(0.0, &kit, &s, &fr, &f, &Touch::default(), Some(b.inset(-2.0)))?;
                over.patch(r, &white, &Over::cut(&s, r));
                let took = at.elapsed();
                over.lay(&s, scene.fx.as_ref().unwrap());
                let part = s.pixels().to_vec();
                scene.lift(&kit, &s, &fr, &f, &Touch::default())?.expect("it fits").lay(&s, scene.fx.as_ref().unwrap());
                println!("{name} {what}: a second in {:.2} ms, at most {} off", took.as_secs_f32() * 1000.0, part.iter().zip(s.pixels()).map(|(a, b)| a.abs_diff(*b)).max().unwrap());
                scene.draw(&kit, &s, &fr, &Facts { pos: 83.0, ..f }, &Touch::default())?;
            }
            kit.write_png(&format!("{out}/theme-{name}-{what}.png"), &Pixels { w: s.w as usize, h: s.h as usize, px: s.pixels().to_vec() })?;
        }
    }
    crate::theme::set("liquid");
    s.at.set((0, 0));
    speed(&kit, &s, &glass, &art)
}

/// How long a frame on the way open takes, and what in it (each the best of 8, every one another size).
fn speed(kit: &Kit, s: &Surface, glass: &[u8], art: &Art) -> Result<()> {
    let song = Facts { time: "9:41 PM".into(), has: true, title: "Blinding Lights".into(), artist: "The Weeknd".into(), playing: true, pos: 83.0, dur: 200.0, vol: 0.4, ..Default::default() };
    let way = |blur: f32| Layer { opacity: 0.6, blur, scale: 0.97 };
    let mut scene = Scene::new();
    scene.set_glass(Some(glass.to_vec()));
    scene.set_art(art.clone());
    for (name, open, shadow) in [("shape only", Layer::OUT, 0.0), ("+ shadows", Layer::OUT, 0.8), ("+ tab, sharp", Layer::IN, 0.8), ("+ tab, blur 1", way(1.0), 0.8), ("+ tab, blur 4", way(4.0), 0.8)] {
        let ms = (0..8).map(|i| {
            let fr = Frame { w: 440.0 + i as f32 * 3.3, h: 220.0 + i as f32 * 2.1, shadow, open: Layer { opacity: if open == Layer::OUT { 0.0 } else { open.opacity }, ..open }, ..opened(1.0) };
            let t = std::time::Instant::now();
            scene.draw(kit, s, &fr, &song, &Touch::default()).unwrap();
            t.elapsed().as_secs_f32() * 1000.0
        });
        println!("on the way, {name:<14} {:>5.1} ms", ms.fold(f32::MAX, f32::min));
    }
    let time = |name: &str, f: &mut dyn FnMut()| {
        let ms = (0..12).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f32() * 1000.0 }).fold(f32::MAX, f32::min);
        println!("  {name:<28} {ms:>5.2} ms");
    };
    let r = Rect::new(95.0, 0.0, 450.0, 230.0);
    let shape = Rect::new(95.0, -60.0, 450.0, 290.0);
    let g = s.bitmap(&Pixels { w: 640, h: 360, px: glass.to_vec() })?;
    let c = Rgba(16.0, 18.0, 30.0, 0.5);
    let on = |f: &dyn Fn()| { s.begin(); f(); s.end().unwrap() };
    time("clear", &mut || on(&|| {}));
    time("glass", &mut || on(&|| s.image_in(&g, Rect::new(0.0, 0.0, 640.0, 360.0), shape, 34.0).unwrap()));
    time("glass, 1:1 bitmap make", &mut || { s.bitmap(&Pixels { w: 640, h: 360, px: glass.to_vec() }).unwrap(); });
    time("flat fill", &mut || on(&|| s.fill(shape, 34.0, c).unwrap()));
    time("radial", &mut || on(&|| s.radial(shape, 34.0, (95.0, 230.0), (540.0, 207.0), &[(0.0, c), (0.6, c.alpha(0.0))], 1.0).unwrap()));
    time("linear", &mut || on(&|| s.linear(shape, 34.0, r, 180.0, &[(0.0, c), (0.4, c.alpha(0.0))]).unwrap()));
    time("clip push + pop", &mut || on(&|| { s.push_clip(kit, shape, 34.0).unwrap(); s.pop() }));
    time("shadow kept", &mut || on(&|| s.shadow(kit, r, 34.0, true, Shadow { y: 6.0, blur: 18.0, spread: -6.0, color: c }).unwrap()));
    let mut i = 0.0;
    time("shadow new", &mut || { i += 1.0; on(&|| s.shadow(kit, Rect { h: r.h + i, ..r }, 34.0, true, Shadow { y: 6.0, blur: 18.0, spread: -6.0, color: c }).unwrap()) });
    let f = &song;
    time("places (text widths)", &mut || { Places::new(kit, r, f, &tab_looks(0)); });
    let still = opened(1.0);
    time("wave", &mut || { scene.wave(kit, s, &still, f, Some(0.3)); });
    time("tab, still", &mut || { scene.draw(kit, s, &still, f, &Touch::default()).unwrap() });
    let px = vec![90u8; 800 * 450 * 4];
    time("half size", &mut || { blur::half(&px, 3200, 681, 288); });
    let (half, hw, hh) = blur::half(&px, 3200, 681, 288);
    let mut p = half.clone();
    time("blur at half size", &mut || blur::blur::<4>(&mut p, hw, hh, 2.5));
    time("back to bytes", &mut || { std::hint::black_box(half.iter().map(|v| (v + 0.5) as u8).collect::<Vec<u8>>()); });
    let small = vec![90u8; 213 * 120 * 4];
    let t = std::time::Instant::now();
    blur::glass(&small, 213, 120, 640, 360);
    println!("a new glass (its own thread) {:.1} ms", t.elapsed().as_secs_f32() * 1000.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matches::Matches;

    /// An island dragged away from the top edge is the same picture, further down.
    #[test]
    fn dragged_down_it_looks_the_same() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        const K: f32 = 1.25;
        const DOWN: usize = 50;
        let kit = Kit::new(K).unwrap();
        let s = Surface::new(&kit, (WIN_W * K) as i32, (WIN_H * K) as i32, K).unwrap();
        let glass = blur::glass(&[90u8; 213 * 120 * 4], 213, 120, 640, 360);
        for tab in 0..crate::scene::TABS {
            let (looks, f) = (tab_looks(tab), Facts { tab, ..Default::default() });
            let r = Rect::new(70.0, 0.0, OPEN.0, OPEN.1);
            let frame = Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(tab), ..opened((tab == 0) as u8 as f32) };
            let draw = |down: usize| {
                s.at.set((0, down as i32));
                let mut scene = Scene::new();
                scene.set_glass(Some(glass.clone()));
                scene.draw(&kit, &s, &frame, &f, &Touch::default()).unwrap();
                s.pixels().to_vec()
            };
            // the panel itself: its shadow is cut at the window's edges
            let (up, low, row) = (draw(0), draw(DOWN), s.w as usize * 4);
            let far = (0..(OPEN.1 * K) as usize * row).filter(|i| up[*i].abs_diff(low[i + DOWN * row]) > 16).count();
            assert_eq!(far, 0, "tab {tab}");
        }
    }

    /// The pictures of the repository's first page, all with made-up content:
    /// NOTCHY_PICTURES=<folder with wallpaper.bgra (213 x 120), cover.png and crest-<id>.png> cargo test pictures -- --ignored
    #[test]
    #[ignore]
    fn pictures() {
        let Ok(dir) = std::env::var("NOTCHY_PICTURES") else { return };
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        const K: f32 = 2.0;
        const NOW: f64 = 1.8e12;
        crate::theme::set_classic(std::env::var_os("NOTCHY_CLASSIC").is_some());
        crate::theme::set_accent(std::env::var("NOTCHY_ACCENT").ok().as_deref().and_then(css_color));
        let kit = Kit::new(K).unwrap();
        let s = Surface::new(&kit, (WIN_W * K) as i32, (WIN_H * K) as i32, K).unwrap();
        let glass = blur::glass(&std::fs::read(format!("{dir}/wallpaper.bgra")).unwrap(), 213, 120, 640, 360);
        let art = Art::from_bytes(&kit, &std::fs::read(format!("{dir}/cover.png")).unwrap(), K).unwrap();
        // every tab is there, the Matches one too
        let mut g = Matches::default();
        g.made_up(NOW, 2);
        let play = g.view(NOW, "Africa/Cairo");
        g.press(1);
        let table = g.view(NOW, "Africa/Cairo");
        let none = Facts { time: "9:41 PM".into(), temp: Some("17°".into()), vol: 0.6, alerts: true, ..Default::default() };
        let song = Facts { has: true, title: "Night Drive".into(), artist: "The Lanterns".into(), playing: true, pos: 83.0, dur: 200.0, lyric: Some("City lights are calling me home".into()), ..none.clone() };
        let mut states = vec![
            ("closed", Frame { info: Layer::IN, ..still(crate::scene::IDLE) }, none.clone()),
            ("song", Frame { compact: Layer::IN, ..still(crate::scene::COMPACT) }, song.clone()),
            ("claude", Frame { compact: Layer::IN, ..still(crate::scene::COMPACT) }, Facts { ai: Some(crate::ai::View { state: crate::ai::State::Working, secs: 134 }), ..none.clone() }),
            ("claude-waits", Frame { compact: Layer::IN, ..still(crate::scene::COMPACT) }, Facts { ai: Some(crate::ai::View { state: crate::ai::State::Waiting, secs: 0 }), ..none.clone() }),
            ("claude-done", Frame { compact: Layer::IN, ..still(crate::scene::COMPACT) }, Facts { ai: Some(crate::ai::View { state: crate::ai::State::Done, secs: 362 }), ..none.clone() }),
            ("recording", Frame { compact: Layer::IN, ..still(crate::scene::COMPACT) }, Facts { rec: Some(83), ..none.clone() }),
        ];
        // the closed notch in each of its looks
        use crate::closed::Face;
        let looks = [("classic", Face::Classic), ("eyes", Face::Eyes), ("black", Face::Black), ("ring", Face::Ring), ("cat", Face::Cat), ("sound", Face::Sound), ("match", Face::Match), ("smoke", Face::Smoke), ("colour", Face::Colour)];
        for (name, face) in looks {
            let idle = Facts { face, gaze: 1, ring: Some((0.76, Rgba(138.0, 180.0, 255.0, 1.0), String::new())), today: Some(("BAR - RMA 10:00 PM".into(), [Rgba(43.0, 98.0, 217.0, 1.0), Rgba(226.0, 226.0, 232.0, 1.0)])), ..none.clone() };
            let played = Facts { face, beat: 0.8, ..song.clone() };
            states.push((format!("look-{name}").leak(), Frame { info: Layer::IN, ..still(crate::scene::IDLE) }, idle.clone()));
            states.push((format!("look-{name}-song").leak(), Frame { compact: Layer::IN, wave: Some(0.3), ..still(crate::scene::COMPACT) }, played.clone()));
            states.push((format!("look-{name}-song-dot").leak(), Frame { compact: Layer::IN, wave: Some(0.3), ..still(crate::scene::COMPACT) }, Facts { dot: 1.0, ..played }));
            states.push((format!("look-{name}-dot").leak(), Frame { info: Layer::IN, ..still(crate::scene::IDLE) }, Facts { dot: 1.0, ..idle.clone() }));
            if matches!(face, Face::Eyes | Face::Cat) {
                states.push((format!("look-{name}-asleep").leak(), Frame { info: Layer::IN, ..still(crate::scene::IDLE) }, Facts { asleep: true, ..idle }));
            }
        }
        let (none, song) = (Facts { matches: play.clone(), ..none }, Facts { matches: play, ..song });
        let mut tab = |name: &'static str, tab: usize, f: Facts| {
            let (looks, f) = (tab_looks(tab), Facts { tab, ..f });
            let r = Rect::new(70.0, 0.0, OPEN.0, OPEN.1);
            states.push((name, Frame { tabs: looks, thumb: Places::new(&kit, r, &f, &looks).thumb(tab), ..opened((tab == 0) as u8 as f32) }, f));
        };
        tab("media", 0, song.clone());
        tab("media-hush", 0, Facts { hush: true, ..song.clone() });
        tab("matches", MATCHES, none.clone());
        // several teams, and a match of the league's
        let mut many = none.matches.clone().unwrap();
        many.teams = [("83", "Barcelona"), ("1", "Al Ahly"), ("86", "Real Madrid")].map(|(id, name)| (id.into(), name.into())).to_vec();
        many.rows[0].ours = false;
        (many.rows[1].hour, many.rows[2].bell) = ("10:00 PM".into(), false);
        // no match is on, and one is alone
        let mut next = many.clone();
        next.rows.remove(0);
        tab("matches-next", MATCHES, Facts { matches: Some(next.clone()), ..none.clone() });
        next.rows.truncate(1);
        next.teams.truncate(1);
        tab("matches-one", MATCHES, Facts { matches: Some(next), ..none.clone() });
        tab("matches-teams", MATCHES, Facts { matches: Some(many), ..none.clone() });
        // over a bright picture and a dark one, and alone
        for (name, back) in [("game-bright", Rgba(250.0, 215.0, 160.0, 1.0)), ("game-dark", Rgba(24.0, 22.0, 34.0, 1.0))] {
            let (w, h) = ((crate::game::SIZE_OF.0 * 2.0) as i32, (crate::game::SIZE_OF.1 * 2.0) as i32);
            let g = Surface::new(&kit, w, h, 2.0).unwrap();
            crate::game::draw(&kit, &g, &crate::game::Figures { fps: Some(144), gpu: Some(64), cpu: Some(91) }).unwrap();
            kit.write_png(&format!("{dir}/game.png"), &Pixels { w: w as usize, h: h as usize, px: g.pixels().to_vec() }).unwrap();
            let px = g.pixels().chunks(4).flat_map(|p| { let o = 1.0 - p[3] as f32 / 255.0; [p[0] as f32 + back.2 * o, p[1] as f32 + back.1 * o, p[2] as f32 + back.0 * o, 255.0].map(|v| v as u8) }).collect();
            kit.write_png(&format!("{dir}/{name}.png"), &Pixels { w: w as usize, h: h as usize, px }).unwrap();
        }
        tab("table", MATCHES, Facts { matches: table, ..none.clone() });
        let v = g.view(NOW, "Africa/Cairo").unwrap();
        g.open(&v, 0);
        g.made_up(NOW, 2);
        tab("events", MATCHES, Facts { matches: g.view(NOW, "Africa/Cairo"), ..none.clone() });
        g.turn(false);
        tab("lineups", MATCHES, Facts { matches: g.view(NOW, "Africa/Cairo"), ..none.clone() });
        tab("prayer", 1, Facts { time: "12:30 PM".into(), prayer: Some(View { foot: "Cairo · Egyptian General Authority of Survey".into(), ..day("العصر", "2:13:00", "اليوم 2:43 PM", 3) }), ..none.clone() });
        let chip = |name: &str, big: &str, own| Chip { name: name.into(), big: big.into(), after: " days", own, ..Default::default() };
        tab("timer", 2, Facts { timer: timer::View { total: 1500.0, left: 1031.0, part: 0.687, running: true, phase: Some(Phase::Focus), chips: vec![chip("Ramadan", "47", None), chip("Holiday", "23", Some(0)), chip("Exam", "68", Some(1))], ..Default::default() }, ..none.clone() });
        let app = |name: &str, vol: f32| sound::App { name: name.into(), vol, ..Default::default() };
        let device = |name: &str| vec![sound::Device { name: name.into(), on: true, ..Default::default() }];
        tab("sound", 3, Facts { sound: sound::View { devices: [device("Speakers"), device("Microphone")], apps: vec![app("Browser", 0.8), app("Music", 0.35), app("Game", 0.6)], ..Default::default() }, ..none.clone() });
        tab("system", 4, Facts { sys: system::View { stats: Some(system::Stats { rx: 2.5e6, tx: 150e3, ping: Some(42), cpu: 0.23, ram: 0.61 }), gpu: Some((0.12, 54.0)), bat: Some((76, true)), bright: Some(60), bars: [0.23, 0.12, 0.61, 0.76], ..Default::default() }, ..none.clone() });
        tab("notes", 5, Facts { lists: lists::View { notes: ["Buy a cable for the monitor", "اشتري هدية يوم الجمعة", "Water the plants"].map(String::from).to_vec(), ..Default::default() }, ..none.clone() });
        let clip = |text: &str, phone| lists::Clip { text: text.into(), phone, ..Default::default() };
        tab("clipboard", 6, Facts { lists: lists::View { clips: vec![clip("IMG_2041.jpg", Some(lists::Kind::Photo)), clip("See you at the station at six", Some(lists::Kind::Text)), clip("https://example.com/recipe", None)], ..Default::default() }, ..none.clone() });
        let mut inbox = crate::inbox::View::default();
        for (i, (app, title, body, rgb)) in [("Mail", "Weekly report", "The numbers are ready", [47, 127, 224]), ("Chat", "Omar", "الماتش الساعة كام؟", [102, 115, 240]), ("WhatsApp", "Sara", "See you at seven", [37, 211, 102]), ("WhatsApp", "Mona", "Call me when you can", [37, 211, 102])].into_iter().enumerate() {
            inbox.add(&serde_json::json!({ "id": i, "app": app, "title": title, "body": body, "rgb": rgb }), NOW + i as f64 * 6e5);
        }
        inbox.tell(NOW + 18e5);
        tab("alerts", ALERTS, Facts { inbox: Some(inbox), ..none.clone() });
        tab("alerts-none", ALERTS, Facts { inbox: Some(Default::default()), ..none.clone() });
        for (name, dot) in [("dot", 1.0), ("dot-coming", 0.5)] {
            states.push((name, Frame { info: Layer::IN, ..still(crate::scene::IDLE) }, Facts { dot, matches: None, ..none.clone() }));
        }
        // other apps' notifications are muted: alone, beside the microphone's mark, and with a song
        for (name, idle, mic_off) in [("hush", true, false), ("hush-mic", true, true), ("hush-song", false, false)] {
            let f = Facts { hush: true, mic_off, dot: 1.0, matches: None, ..if idle { none.clone() } else { song.clone() } };
            let (w, h, r) = if idle { crate::scene::IDLE } else { crate::scene::COMPACT };
            let on = |b| if b { Layer::IN } else { Layer::OUT };
            states.push((name, Frame { info: on(idle), compact: on(!idle), mark: true, wave: Some(0.3), ..still((w + wider(idle, f.marks(), false), h, r)) }, f));
        }
        // beside the camera's and the microphone's own dots
        for (name, used) in [("dot-camera", [vec![], vec!["Camera".into()]]), ("dot-call", [vec!["Zoom".into()], vec!["Zoom".into()]])] {
            states.push((name, Frame { info: Layer::IN, dots: Dots::Closed, ..still((crate::scene::IDLE.0 + wider(true, 0, true), crate::scene::IDLE.1, crate::scene::IDLE.2)) }, Facts { dot: 1.0, matches: None, sys: system::View { used, ..Default::default() }, ..none.clone() }));
        }
        // other apps' notifications, on glass
        let long = "This message is much longer than two lines, so its end is cut here and all of it shows under the mouse, while the island grows as far down as its words need";
        for (name, title, body, full, plain) in [("message", "Sara", "See you at seven", false, true), ("message-icon", "Sara", "See you at seven", false, false), ("message-ar", "سارة (+2)", "أشوفك الساعة سبعة عند المحطة، ومتنساش تجيب الكتاب معاك عشان محتاجاه بكرة", false, false), ("message-long", "Weekly report", long, false, false), ("message-full", "Weekly report", long, true, false), ("message-title", "Backup finished", "", false, true)] {
            let mut t = Toast { note: Note::App, title: title.into(), body: body.into(), value: "Open".into(), color: Some(Rgba(37.0, 211.0, 102.0, 1.0)), full, plain, ..Default::default() };
            let h = t.fit(&kit);
            if full {
                t.size.1 = h;
            }
            states.push((name, Frame { toast: Layer::IN, shadow: 1.0, tint: 1.0, look: Look::Note, ..still(t.room()) }, Facts { toast: t, ..none.clone() }));
        }
        let mut alert = |name: &'static str, t: Toast| states.push((name, Frame { toast: Layer::IN, ..still(t.room()) }, Facts { toast: t, ..none.clone() }));
        alert("phone", Toast { note: Note::Phone, label: "Send and receive".into(), value: "Waiting".into(), code: crate::qr::code("https://github.com/VboGamal/notchy"), ..Default::default() });
        alert("came", Toast { note: Note::Phone, label: "Photo from your phone".into(), value: "IMG_2041.jpg, 2.4 MB".into(), kind: lists::Kind::Photo, ..Default::default() });
        alert("to-phone", Toast { note: Note::Phone, label: "Send and receive".into(), value: "2 files ready".into(), code: crate::qr::code("https://github.com/VboGamal/notchy"), ..Default::default() });
        alert("kickoff", Toast { note: Note::Kickoff, label: "Espanyol - Barcelona".into(), value: "in 10 min".into(), ..Default::default() });
        let out = Toast { note: Note::Lineup, stays: true, label: "Line-ups are out".into(), value: "Espanyol - Barcelona, 10:00 PM".into(), ids: ["5".into(), "83".into()], ..Default::default() };
        states.push(("lineup-out", Frame { toast: Layer::IN, shadow: 1.0, tint: 1.0, look: Look::Note, ..still(out.room()) }, Facts { toast: out, ..none.clone() }));
        // on its way in
        let coming = states.iter().find(|s| s.0 == "message-icon").unwrap().clone();
        for (name, at) in [("message-in-1", 0.12), ("message-in-2", 0.25), ("message-in-3", 0.4)] {
            states.push((name, Frame { party: Some(at), ..coming.1.clone() }, coming.2.clone()));
        }
        let mut g = Matches::default();
        g.made_up(NOW, 1);
        let goal = g.made_up(NOW, 2).pop();
        let goal = Facts { matches: g.view(NOW, "Africa/Cairo").map(|v| crate::matches::View { goal, ..v }), ..none.clone() };
        let banner = Frame { shadow: 1.0, tint: 1.0, look: Look::Open, glow: 1.0, peek: Layer::IN, ..still(PEEK) };
        states.push(("goal-band", Frame { party: Some(1.0), ..banner.clone() }, goal.clone()));
        states.push(("goal", banner, goal));
        // the tabs beside the two pieces too, where their names are not in the card
        let beside: Vec<_> = states.iter().filter(|s| s.1.open.opacity > 0.0).map(|(n, a, f)| (&*format!("three-{n}").leak(), a.clone(), Facts { wide: true, ..f.clone() })).map(|(n, a, f)| (n, Frame { h: open_size(&f).1, ..a }, f)).collect();
        states.extend(beside);
        for (name, frame, facts) in states {
            let mut scene = Scene::new();
            scene.set_glass(Some(glass.clone()));
            scene.set_art(art.clone());
            if facts.toast.note == Note::App && !facts.toast.plain {
                scene.set_pic(Some(super::square(84, [102, 211, 37])));
            }
            // made-up crests: the real ones are the clubs' own
            for id in ["83", "86", "1", "2", "3", "4", "5", "6"] {
                if cfg!(feature = "store") {
                    let of = |short: &str, a, b| crate::matches::Badge { short: short.into(), colors: [a, b] };
                    let (white, red) = (Rgba(242.0, 242.0, 246.0, 1.0), Rgba(202.0, 54.0, 36.0, 1.0));
                    let b = match id {
                        "83" => of("BAR", Rgba(43.0, 79.0, 163.0, 1.0), Rgba(178.0, 34.0, 68.0, 1.0)),
                        "86" | "1" => of("RMA", white, Rgba(200.0, 176.0, 98.0, 1.0)),
                        "2" => of("ATM", red, white),
                        "3" => of("BET", Rgba(31.0, 154.0, 77.0, 1.0), white),
                        _ => of("SEV", white, red),
                    };
                    scene.set_name(id, &b, K);
                    continue;
                }
                scene.set_crest(&kit, id, &std::fs::read(format!("{dir}/crest-{id}.png")).unwrap(), K);
            }
            s.at.set(crate::app::spot_in_window(&s, &frame, 320.0, 0.0, 1.0));
            scene.draw(&kit, &s, &frame, &facts, &Touch::default()).unwrap();
            kit.write_png(&format!("{dir}/{name}.png"), &Pixels { w: s.w as usize, h: s.h as usize, px: s.pixels().to_vec() }).unwrap();
        }
    }

    /// The open island with its two pieces, made-up content: a folder as for `pictures`.
    #[test]
    #[ignore]
    fn wide() {
        use crate::scene::wings::{self, Lit};
        let Ok(dir) = std::env::var("NOTCHY_PICTURES") else { return };
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        const K: f32 = 1.5;
        const NOW: f64 = 1.8e12;
        crate::theme::set_classic(std::env::var_os("NOTCHY_CLASSIC").is_some());
        crate::theme::set_accent(std::env::var("NOTCHY_ACCENT").ok().as_deref().and_then(css_color));
        let kit = Kit::new(K).unwrap();
        let s = Surface::new(&kit, (WIN_W * K) as i32, (WIN_H * K) as i32, K).unwrap();
        let small = std::fs::read(format!("{dir}/wallpaper.bgra")).unwrap();
        let glass = blur::glass(&small, 213, 120, 640, 360);
        let art = Art::from_bytes(&kit, &std::fs::read(format!("{dir}/cover.png")).unwrap(), K).unwrap();
        let mut g = Matches::default();
        g.made_up(NOW, 2);
        let day = Side { day: "Thu 24".into(), sky: Some(crate::system::sky(1, false)), ..Default::default() };
        let next = crate::prayer::View { name: "العشاء", left: "1:12:40".into(), at: "7:02 PM".into(), hijri: "5 رجب 1448".into(), ramadan: None, rows: vec![], foot: "Cairo".into() };
        let facts = Facts { wide: true, time: "5:49 PM".into(), temp: Some("17°".into()), vol: 0.62, side: day, prayer: Some(next), matches: g.view(NOW, "Africa/Cairo"), inbox: Some(Default::default()), sys: system::View { bright: Some(75), stats: Some(system::Stats { rx: 2.5e6, tx: 150e3, ping: Some(42), cpu: 0.23, ram: 0.61 }), gpu: Some((0.12, 54.0)), bat: Some((76, true)), bars: [0.23, 0.12, 0.61, 0.76], ..Default::default() }, has: true, title: "Night Drive".into(), artist: "The Lanterns".into(), playing: true, pos: 83.0, dur: 200.0, lyric: Some("City lights are calling me home".into()), ..Default::default() };
        let quiet = Facts { matches: None, ..facts.clone() };
        let facts = Facts { time: "12:49 PM".into(), ..facts };
        let bare = Facts { wide: true, time: "12:49 PM".into(), ..Default::default() };
        for (name, tab, pose, over, room, facts) in [("song", 0, Pose::Top, None, wings::W, &facts), ("timer", 2, Pose::Low, Some(3), wings::W, &facts), ("system", 4, Pose::Top, Some(10), wings::W, &facts), ("least", MATCHES, Pose::Top, None, wings::LEAST, &facts), ("bare", 6, Pose::Top, None, wings::LEAST, &bare), ("no-match", 5, Pose::Top, None, wings::W, &quiet)] {
            let f = Facts { tab, ..facts.clone() };
            let mut scene = Scene::new();
            scene.set_glass(Some(glass.clone()));
            scene.set_art(art.clone());
            for id in ["83", "86", "1", "2", "3", "4", "5", "6"] {
                scene.set_crest(&kit, id, &std::fs::read(format!("{dir}/crest-{id}.png")).unwrap(), K);
            }
            let fr = Frame { pose, ..opened(1.0) };
            scene.draw(&kit, &s, &fr, &f, &Touch::default()).unwrap();
            let save = |name: String, s: &Surface| kit.write_png(&format!("{dir}/{name}.png"), &Pixels { w: s.w as usize, h: s.h as usize, px: s.pixels().to_vec() }).unwrap();
            save(format!("wide-{name}-1"), &s);
            for left in [true, false] {
                let w = Surface::new(&kit, (wings::WIN.0 * K) as i32, (wings::WIN.1 * K) as i32, K).unwrap();
                w.at.set((0, if pose == Pose::Top { 0 } else { (wings::LOW * K) as i32 }));
                let mut one = Scene::new();
                one.set_glass_of(Some(blur::glass(&small, 213, 120, wings::WIN.0 as usize, wings::WIN.1 as usize)), wings::WIN.0 as usize, wings::WIN.1 as usize);
                let mut lit = Lit::default();
                if let Some(i) = over.filter(|_| !left) {
                    lit.hover[i] = 1.0;
                }
                one.wing(&scene, &kit, &w, left, room, &fr, &f, &lit).unwrap();
                save(format!("wide-{name}-{}", if left { 0 } else { 2 }), &w);
            }
        }
    }

    /// The bar over a browser's white page, made-up content: a folder with a cover.png.
    #[test]
    #[ignore]
    fn bar() {
        use crate::scene::{bar, Target};
        let Ok(dir) = std::env::var("NOTCHY_PICTURES") else { return };
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        const K: f32 = 1.5;
        let kit = Kit::new(K).unwrap();
        let (w, h) = ((WIN_W * K) as usize, (WIN_H * K) as usize);
        let new = || Surface::new(&kit, w as i32, h as i32, K).unwrap();
        let page = new();
        page.begin();
        page.fill(Rect::new(0.0, 0.0, WIN_W, WIN_H), 0.0, Rgba(255.0, 255.0, 255.0, 1.0)).unwrap();
        for i in 0..18 {
            page.text(&kit, "The quick brown fox jumps over the lazy dog, and the page goes on with more words to read here.", font(13.0, 400), 20.0, 6.0 + 20.0 * i as f32, 0.0, 1000.0, false, Rgba(32.0, 33.0, 36.0, 1.0)).unwrap();
        }
        page.end().unwrap();
        let small: Vec<u8> = (0..120 * 213).flat_map(|i| { let at = ((i / 213) * h / 120 * w + (i % 213) * w / 213) * 4; page.pixels()[at..at + 4].to_vec() }).collect();
        let glass = blur::glass(&small, 213, 120, 640, 360);
        let art = Art::from_bytes(&kit, &std::fs::read(format!("{dir}/cover.png")).unwrap(), K).unwrap();
        let day = Side { day: "24 Thu".into(), ..Default::default() };
        let song = Facts { time: "5:49 PM".into(), vol: 0.62, side: day, inbox: Some(Default::default()), sys: system::View { bright: Some(75), stats: Some(system::Stats { rx: 2.5e6, tx: 150e3, ping: Some(42), cpu: 0.23, ram: 0.61 }), gpu: Some((0.12, 54.0)), bat: Some((76, true)), bars: [0.23, 0.12, 0.61, 0.76], ..Default::default() }, has: true, title: "Night Drive".into(), artist: "The Lanterns".into(), playing: true, pos: 83.0, dur: 200.0, ..Default::default() };
        for clear in [false, true] {
            for (name, tool, pop, tab, has, over) in [("bar", None, 0.0, 0, true, None), ("sound", Some(3), 1.0, 0, true, Some(Target::Tab(3))), ("system", Some(4), 1.0, 4, true, None), ("timer", Some(2), 1.0, 2, true, None), ("notes", Some(5), 1.0, 5, true, None), ("way", Some(4), 0.5, 4, true, None), ("quiet", None, 0.0, 0, false, Some(Target::Tab(5)))] {
                let f = Facts { tab, has, bar: Some(bar::View { tool, pop, clear }), ..song.clone() };
                let mut scene = Scene::new();
                scene.set_glass(Some(glass.clone()));
                scene.set_art(art.clone());
                let s = new();
                s.at.set((0, (294.0 * K) as i32));
                let mut t = Touch::default();
                if let Some(o) = over {
                    t.hover[o.index()] = 1.0;
                }
                scene.draw(&kit, &s, &Frame { pose: Pose::Low, shadow: 1.0, tint: 1.0, look: Look::Open, open: Layer::IN, ..still(bar::size(&f)) }, &f, &t).unwrap();
                let px = page.pixels().chunks_exact(4).zip(s.pixels().chunks_exact(4)).flat_map(|(a, b)| std::array::from_fn::<u8, 4, _>(|i| (b[i] as u32 + a[i] as u32 * (255 - b[3] as u32) / 255).min(255) as u8)).collect();
                kit.write_png(&format!("{dir}/bar-{name}{}.png", if clear { "-clear" } else { "" }), &Pixels { w, h, px }).unwrap();
            }
        }
    }

    /// The upright panel with each tool: a folder with wallpaper.bgra, cover.png and the crests, as for `pictures`.
    #[test]
    #[ignore]
    fn tall() {
        use crate::scene::{tall::{View as Tall, SIZE}, Target};
        let Ok(dir) = std::env::var("NOTCHY_PICTURES") else { return };
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        const K: f32 = 1.75;
        crate::theme::set(&std::env::var("NOTCHY_THEME").unwrap_or("liquid".into()));
        crate::theme::set_accent(std::env::var("NOTCHY_ACCENT").ok().as_deref().and_then(css_color));
        let kit = Kit::new(K).unwrap();
        let s = Surface::new(&kit, (WIN_W * K) as i32, (470.0 * K) as i32, K).unwrap();
        let glass = blur::glass(&std::fs::read(format!("{dir}/wallpaper.bgra")).unwrap(), 213, 120, 640, 360);
        let art = Art::from_bytes(&kit, &std::fs::read(format!("{dir}/cover.png")).unwrap(), K).unwrap();
        for (i, (name, f)) in super::tall_states().into_iter().enumerate() {
            // every other one on the right side
            let right = i % 2 == 1;
            let f = Facts { tall: Some(Tall { right }), ..f };
            let mut scene = Scene::new();
            scene.set_glass(Some(glass.clone()));
            scene.set_art(art.clone());
            for id in ["83", "86", "1", "2", "3", "4", "5", "6"] {
                scene.set_crest(&kit, id, &std::fs::read(format!("{dir}/crest-{id}.png")).unwrap(), K);
            }
            let fr = Frame { pose: if right { Pose::Right } else { Pose::Left }, shadow: 1.0, tint: 1.0, look: Look::Open, open: Layer::IN, tabs: tab_looks(f.tab), dots: Dots::Open, ..still(SIZE) };
            s.at.set(crate::app::spot_in_window(&s, &fr, 0.0, 235.0, 1.0));
            let mut t = Touch::default();
            for o in [Target::Row(1), Target::Tab(3)] {
                t.hover[o.index()] = 1.0;
            }
            scene.draw(&kit, &s, &fr, &f, &t).unwrap();
            // over a white page, only its part of it
            let (w, all) = ((330.0 * K) as usize * 4, s.w as usize * 4);
            let part = if right { all - w..all } else { 0..w };
            let px = s.pixels().chunks_exact(all).flat_map(|l| l[part.clone()].chunks_exact(4)).flat_map(|p| std::array::from_fn::<u8, 4, _>(|i| (p[i] as u32 + 245 * (255 - p[3] as u32) / 255).min(255) as u8)).collect();
            kit.write_png(&format!("{dir}/tall-{name}.png"), &Pixels { w: w / 4, h: s.h as usize, px }).unwrap();
        }
    }
}