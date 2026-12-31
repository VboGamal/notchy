// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! System in the upright panel: a card for each number, the brightness and Boost.
use super::*;

pub(super) const BRIGHT: (f32, f32, f32) = (28.0, 328.0, 136.0);
const BOOST: Rect = Rect::new(0.0, 356.0, 72.0, 30.0);
const CARD: f32 = 46.0;

pub(super) fn parts(v: &system::View) -> Vec<(Target, Rect)> {
    let mut l = vec![(Target::Boost, BOOST)];
    if v.bright.is_some() {
        l.push((Target::Bright, grip(BRIGHT)));
    }
    l
}

impl Scene {
    pub(super) fn tall_system(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), v: &system::View, t: &Touch) -> Result<()> {
        let (name, big, small) = (font(13.0, 500), Font { size: 17.0, weight: 700, ..TIME }, Font { tabular: true, ..font(12.0, 400) });
        let percent = |p: f32| format!("{}%", (p * 100.0).round());
        let mut at = y + TOP;
        // its name, its number at the end with a word before it, and under them how full it is
        let mut card = |label: &str, said: &str, word: Option<(String, Rgba)>, full: Option<f32>| -> Result<Rect> {
            let b = s.snap_rect(Rect::new(x, at, W, CARD));
            at += CARD + 7.0;
            panel(kit, s, b, 15.0)?;
            let (l, end) = (b.x + 14.0, b.x + b.w - 14.0);
            s.text(kit, label, name, l, b.y + 18.0 - kit.line(name) / 2.0, 0.0, 100.0, false, SOFT)?;
            self.to_right(kit, s, said, big, end, b.y + 18.0 - kit.line(big) / 2.0, 0.0, WHITE)?;
            if let Some((w, c)) = word {
                self.to_right(kit, s, &w, small, end - kit.measure(said, big) - 7.0, b.y + 19.0 - kit.line(small) / 2.0, 0.0, c)?;
            }
            if let Some(p) = full {
                let line = Rect::new(l, b.y + 34.0, end - l, 5.0);
                s.fill(s.snap_rect(line), 3.0, white(0.18))?;
                if p > 0.0 {
                    s.fill(s.snap_rect(Rect { w: (line.w * p.min(1.0)).max(5.0), ..line }), 3.0, MINT)?;
                }
            }
            Ok(b)
        };
        let down = v.stats.as_ref().map_or("—".into(), |n| format!("↓ {}", system::rate(n.rx)));
        let net = card("Internet", &down, None, None)?;
        let (full, plugged) = v.bat.unwrap_or((100, true));
        let word = if !plugged { "on battery" } else if full >= 100 { "full" } else { "charging" };
        card("Battery", &format!("{full}%"), Some((word.into(), DIM)), Some(v.bars[3]))?;
        let (cpu, ram) = v.stats.as_ref().map_or((0.0, 0.0), |n| (n.cpu, n.ram));
        card("CPU", &percent(cpu), None, Some(v.bars[0]))?;
        if let Some((load, temp)) = v.gpu {
            let c = if temp >= 85.0 { BAD } else if temp >= 75.0 { FAIR } else { DIM };
            card("GPU", &percent(load), Some((format!("{}°C", temp.round()), c)), Some(v.bars[1]))?;
        }
        let was = if let system::Boost::Done { was, .. } = &v.boost { Some((format!("was {}", percent(*was)), MINT)) } else { None };
        card("Memory", &percent(ram), was, Some(v.bars[2]))?;
        if let Some(n) = &v.stats {
            let (l, end, line) = (net.x + 14.0, net.x + net.w - 14.0, net.y + 36.0 - kit.line(small) / 2.0);
            s.text(kit, &format!("↑ {}", system::rate(n.tx)), small, l, line, 0.0, 120.0, false, DIM)?;
            if let Some(ms) = n.ping {
                self.to_right(kit, s, &format!("{ms} ms"), small, end, line, 0.0, if ms < 60 { GOOD } else if ms <= 120 { FAIR } else { BAD })?;
            }
        }

        if let Some(b) = v.bright {
            let (lx, ly, w) = (x + BRIGHT.0, y + BRIGHT.1, BRIGHT.2);
            s.icon(kit, SUN, Rect::new(x, ly - 9.0, 18.0, 18.0), S, SOFT)?;
            slider(kit, s, (lx, ly, w), b as f32 / 100.0, t.hover[Target::Bright.index()])?;
            let digits = Font { tabular: true, ..font(13.0, 500) };
            self.to_right(kit, s, &format!("{b}%"), digits, x + W, ly - kit.line(digits) / 2.0, 0.0, WHITE)?;
        }
        let (p, f, busy) = (s.snap_rect(moved(BOOST, x, y)), font(13.0, 700), v.boost == system::Boost::Busy);
        s.fill(p, 15.0, if busy { MINT.alpha(0.55) } else { MINT })?;
        s.fill(p, 15.0, white(0.25 * t.hover[Target::Boost.index()]))?;
        self.middle(kit, s, p, if busy { "..." } else { "Boost" }, f, p.y + 15.0 - kit.line(f) / 2.0, PLAY_INK)?;
        // what that did, or who uses the microphone or camera
        let [mic, cam] = &v.used;
        let who: Vec<String> = [("Camera", cam), ("Mic", mic)].iter().filter(|(_, u)| !u.is_empty()).map(|(n, u)| format!("{n}: {}", u.join(", "))).collect();
        let (said, c) = match &v.boost {
            system::Boost::Done { said, .. } => (said.to_string(), MINT),
            _ if who.is_empty() => ("Camera and mic not in use".into(), DIM),
            _ => (who.join(" · "), if cam.is_empty() { ORANGE } else { GREEN }),
        };
        let (from, small) = (x + BOOST.w + 10.0, font(12.0, 500));
        let said = kit.cut(&said, small, W - BOOST.w - 10.0, 2);
        let n = kit.lines(&said, small, W - BOOST.w - 10.0) as f32;
        s.text(kit, &said, small, from, y + BOOST.y + 15.0 - n * 7.5, 15.0, W - BOOST.w - 10.0, true, c)
    }
}