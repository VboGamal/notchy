//! The same states as ref/ref.mjs, drawn here, against the page's own pictures.
use windows::core::Result;

use crate::{blur, paint::*, scene::*};

const K: f32 = 1.25;

fn still(size: (f32, f32, f32)) -> Frame {
    Frame { cx: 320.0, w: size.0, h: size.1, r: size.2, is_line: false, shadow: 0.0, lift: 1.0, tint: 0.0, sheen_open: false, edge: 0.0, glow: 0.0, info: Layer::OUT, compact: Layer::OUT, open: Layer::OUT, art: 1.0, art_glow: 1.0, wave: 0.0, solid: false }
}
fn opened(glow: f32) -> Frame {
    Frame { shadow: 1.0, tint: 1.0, sheen_open: true, edge: 1.0, glow, open: Layer::IN, ..still(OPEN) }
}

pub fn run(refs: &str, out: &str) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let kit = Kit::new(K)?;
    let s = Surface::new(&kit, (WIN_W * K) as i32, (WIN_H * K) as i32, K)?;
    let glass = blur::glass(&std::fs::read(format!("{refs}/backdrop.bgra"))?, 213, 120);
    let art = Art::from_bytes(&kit, &std::fs::read(format!("{refs}/art.png"))?, K)?;
    let long = "A much longer song title that cannot fit on one line of the card";
    let song = Facts { time: "9:41 PM".into(), temp: Some("17°".into()), has: true, title: "Blinding Lights".into(), artist: "The Weeknd".into(), playing: true, pos: 83.0, dur: 200.0, browser: false, lyric: None, vol: 0.4 };
    let none = Facts { has: false, playing: false, ..song.clone() };
    let states: Vec<(&str, Frame, Facts, bool)> = vec![
        ("idle", Frame { info: Layer::IN, ..still(IDLE) }, none.clone(), true),
        ("compact", Frame { compact: Layer::IN, ..still(COMPACT) }, song.clone(), true),
        ("line", Frame { is_line: true, lift: 0.0, ..still(LINE) }, song.clone(), true),
        ("open-empty", opened(0.0), none, true),
        ("open-playing", opened(1.0), song.clone(), true),
        ("open-paused", Frame { art: 0.0, art_glow: 0.0, ..opened(1.0) }, Facts { playing: false, ..song.clone() }, true),
        ("open-long-noart", opened(1.0), Facts { title: long.into(), artist: "Someone".into(), browser: true, ..song.clone() }, false),
        ("open-recording", Frame { solid: true, ..opened(1.0) }, song.clone(), true),
        ("open-lyrics", opened(1.0), Facts { lyric: Some("I said, ooh, I am blinded by the lights".into()), ..song }, true),
    ];
    if std::env::var("NT_WIDTHS").is_ok() {
        for (t, f, want) in [("Media", font(14.0, 600), 39.344), ("Blinding Lights", Font { spacing: -0.16, ..font(16.0, 600) }, 104.406), ("The Weeknd", font(12.5, 400), 67.203), ("9:41 PM", Font { tabular: true, ..font(14.0, 600) }, 50.719), ("-1:57", Font { tabular: true, ..font(12.0, 500) }, 27.469), ("17°", font(13.0, 600), 17.219)] {
            println!("{t:<16} {:>8.3} page {want:>8.3}", kit.measure(t, f));
        }
    }
    let placeholder = Art::placeholder(&kit, &format!("{long}Chrome"), K)?;
    println!("{:<16} {:>9} {:>6} {:>9}", "state", "mean diff", "max", "px > 16");
    for (name, frame, facts, real_art) in states {
        let mut scene = Scene::new();
        scene.set_glass(Some(glass.clone()));
        scene.set_art(if real_art { art.clone() } else { placeholder.clone() });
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
    Ok(())
}
