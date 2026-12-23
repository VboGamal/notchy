//! The same states as ref/ref.mjs, drawn here, against the page's own pictures.
use windows::core::Result;

use crate::{blur, paint::*, scene::*};

const K: f32 = 1.25;

fn still(size: (f32, f32, f32)) -> Frame {
    Frame { cx: 320.0, w: size.0, h: size.1, r: size.2, is_line: false, shadow: 0.0, tint: 0.0, sheen_open: false, edge: 0.0, glow: 0.0, info: Layer::OUT, compact: Layer::OUT, open: Layer::OUT, art: 1.0, art_glow: 1.0, wave: Some(0.0), gear: 0.0, solid: false }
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
        ("line", Frame { is_line: true, ..still(LINE) }, song.clone(), true),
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
    time("places (text widths)", &mut || { Places::new(kit, r, f); });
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
    blur::glass(&small, 213, 120);
    println!("a new glass (its own thread) {:.1} ms", t.elapsed().as_secs_f32() * 1000.0);
    Ok(())
}