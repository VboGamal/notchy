// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The System tab.
use super::*;

/// How high the System tab's two rows are.
pub(super) fn system_row(r: Rect) -> f32 {
    ((r.h - 108.0) / 2.0).max(0.0)
}
/// The button at the top of the Memory card.
pub(super) fn boost_pill(r: Rect) -> Rect {
    let h = system_row(r);
    Rect::new(r.x + 16.0 + 468.0 - 68.0, 62.0 + h + h.max(71.0) / 2.0 - 30.0, 56.0, 22.0)
}
pub(super) fn bright_line(r: Rect) -> (f32, f32, f32) {
    (r.x + 47.0, 81.0 + 2.0 * system_row(r), 113.0)
}
/// The System tab's bars, each as full as its number: CPU, graphics card, memory, battery.
pub(super) fn full_bars(s: &Surface, r: Rect, v: &system::View) -> [Rect; 4] {
    let (x, h) = (r.x + 28.0, system_row(r));
    let (y, w) = (62.0 + h + h.max(71.0) / 2.0 + 22.5, if v.gpu.is_some() { 126.663 } else { 206.0 });
    let all = [(x, y, w), (x + w + 32.0, y, if v.gpu.is_some() { w } else { 0.0 }), (x + 444.0 - w, y, w), (x + 314.663, 54.0 + h.max(77.0) / 2.0 + 22.5, 129.337)];
    std::array::from_fn(|i| {
        let (x, y, w) = all[i];
        s.snap_rect(Rect::new(x, y, w * v.bars[i].clamp(0.0, 1.0), 5.0))
    })
}

fn meter_fonts() -> (Font, Font) {
    (Font { size: 20.0, ..TIME }, Font { tabular: true, ..font(13.0, 400) })
}
fn percent(p: f32) -> String {
    format!("{}%", (p * 100.0).round())
}

impl Scene {
    /// The Memory card's number and its button.
    pub(super) fn memory(&self, kit: &Kit, s: &Surface, r: Rect, v: &system::View, hover: f32) -> Result<()> {
        let (big, small) = meter_fonts();
        let pill = boost_pill(r);
        let (x, y) = (r.x + if v.gpu.is_some() { 345.337 } else { 266.0 }, pill.y + 30.0);
        // (while it is seen working the number goes down with its bar)
        let ram = percent(if v.pull.is_some() { v.bars[2] } else { v.stats.as_ref().map_or(0.0, |n| n.ram) });
        s.text(kit, &ram, big, x, y - 10.9, 0.0, 1000.0, false, WHITE)?;
        if let system::Boost::Done { was, .. } = &v.boost {
            s.text(kit, &format!("was {}", percent(*was)), small, x + kit.measure(&ram, big) + 6.0, y - 3.7, 0.0, 1000.0, false, MINT)?;
        }
        self.boost_button(kit, s, s.snap_rect(pill), full_bars(s, r, v)[2], 1.0, (font(12.0, 700), Rgba(6.0, 38.0, 27.0, 1.0)), hover, v)
    }
    pub(super) fn system(&self, kit: &Kit, s: &Surface, r: Rect, v: &system::View, t: &Touch, bars: bool) -> Result<()> {
        let (x, h) = (r.x + 16.0, system_row(r));
        let (name, sub) = (font(12.0, 500), Font { tabular: true, ..font(12.0, 400) });
        let (big, small) = meter_fonts();
        // a number with a word after it and its bar; its middle at `y`
        let meter = |x: f32, w: f32, y: f32, h: f32, label: &str, value: String, after: Option<(String, Rgba)>| -> Result<()> {
            panel(kit, s, s.snap_rect(Rect::new(x, y - h / 2.0, w, h)), 16.0)?;
            let (x, w) = (x + 12.0, w - 24.0);
            s.text(kit, label, name, x, y - 27.5, 0.0, 1000.0, false, SOFT)?;
            s.text(kit, &value, big, x, y - 10.9, 0.0, 1000.0, false, WHITE)?;
            if let Some((word, c)) = after {
                s.text(kit, &word, small, x + kit.measure(&value, big) + 6.0, y - 3.7, 0.0, 1000.0, false, c)?;
            }
            s.fill(s.snap_rect(Rect::new(x, y + 22.5, w, 5.0)), 3.0, white(0.14))
        };
        // the internet, and the battery
        let first = h.max(77.0);
        panel(kit, s, s.snap_rect(Rect::new(x, 54.0, 306.663, first)), 16.0)?;
        let y = 54.0 + first / 2.0;
        s.text(kit, "Internet", name, x + 12.0, y - 30.5, 0.0, 1000.0, false, SOFT)?;
        let down = v.stats.as_ref().map_or("—".into(), |n| format!("↓ {}", system::rate(n.rx)));
        s.text(kit, &down, big, x + 12.0, y - 13.9, 0.0, 1000.0, false, WHITE)?;
        if let Some(n) = &v.stats {
            let up = format!("↑ {}{}", system::rate(n.tx), if n.ping.is_some() { ", " } else { "" });
            s.text(kit, &up, sub, x + 12.0, y + 14.5, 0.0, 1000.0, false, DIM)?;
            if let Some(ms) = n.ping {
                s.text(kit, &format!("{ms} ms"), sub, x + 12.0 + kit.measure(&up, sub), y + 14.5, 0.0, 1000.0, false, if ms < 60 { GOOD } else if ms <= 120 { FAIR } else { BAD })?;
            }
        }
        let (full, plugged) = v.bat.unwrap_or((100, true));
        let word = if !plugged { "on battery" } else if full >= 100 { "full" } else { "charging" };
        meter(x + 314.663, 153.337, y, first, "Battery", format!("{full}%"), Some((word.into(), DIM)))?;
        // the processor, the graphics card, the memory
        let (second, top) = (h.max(71.0), 62.0 + h);
        let y = top + second / 2.0;
        let cpu = v.stats.as_ref().map_or(0.0, |n| n.cpu);
        let w = if v.gpu.is_some() { 150.663 } else { 230.0 };
        meter(x, w, y, second, "CPU", percent(cpu), None)?;
        if let Some((load, temp)) = v.gpu {
            let c = if temp >= 85.0 { BAD } else if temp >= 75.0 { FAIR } else { DIM };
            meter(x + w + 8.0, w, y, second, "GPU", percent(load), Some((format!("{}°C", temp.round()), c)))?;
        }
        meter(x + 468.0 - w, w, y, second, "Memory", String::new(), None)?;
        for b in full_bars(s, r, v).into_iter().filter(|b| bars && b.w > 0.0) {
            s.fill(b, 3.0, MINT)?;
        }
        // (while it works it goes over the still picture with the bars)
        if bars || v.pull.is_none() {
            self.memory(kit, s, r, v, t.hover[Target::Boost.index()])?;
        }

        // the brightness, and who uses the microphone or camera
        let line = bright_line(r);
        let mut at = x + 4.0;
        if let Some(b) = v.bright {
            s.icon(kit, SUN, Rect::new(at, line.1 - 8.5, 17.0, 17.0), S, SOFT)?;
            slider(kit, s, line, b as f32 / 100.0, t.hover[Target::Bright.index()])?;
            self.to_right(kit, s, &format!("{b}%"), Font { tabular: true, ..font(13.0, 500) }, x + 194.0, line.1 - 8.79, 0.0, WHITE)?;
            at = x + 208.0;
        }
        if let system::Boost::Done { said, .. } = &v.boost {
            return s.text(kit, said, font(13.0, 600), at, line.1 - 8.79, 0.0, x + 464.0 - at, false, MINT);
        }
        let [mic, cam] = &v.used;
        let who: Vec<String> = [("Camera", cam), ("Mic", mic)].iter().filter(|(_, u)| !u.is_empty()).map(|(n, u)| format!("{n}: {}", u.join(", "))).collect();
        if who.is_empty() {
            return s.text(kit, "Camera and mic not in use", font(13.0, 400), at, line.1 - 8.79, 0.0, 1000.0, false, DIM);
        }
        let c = if cam.is_empty() { ORANGE } else { GREEN };
        let dot = s.snap_rect(Rect::new(at, line.1 - 3.2, 8.0, 8.0));
        // the page cuts the glow where the words' box starts and ends
        s.push_box(Rect::new(at, line.1 - 8.79, x + 464.0 - at, 17.5));
        s.shadow(kit, dot, 4.0, false, Shadow { y: 0.0, blur: 8.0, spread: 0.0, color: c })?;
        s.fill(dot, 4.0, c)?;
        s.pop_box();
        s.text(kit, &who.join(" · "), font(13.0, 500), at + 16.0, line.1 - 8.79, 0.0, x + 448.0 - at, false, WHITE)
    }
}
