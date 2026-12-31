// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Sound in the upright panel: the speakers, the microphone, and each app's own volume.
use super::*;

pub(super) const VOLUME: (f32, f32, f32) = (41.0, 85.0, W - 55.0);
const CARDS: [Rect; 3] = [Rect::new(0.0, TOP, W, 92.0), Rect::new(0.0, 148.0, W, 76.0), Rect::new(0.0, 232.0, W, END - 232.0)];
/// The apps' own box in their card, and how high one is.
const APPS: Rect = Rect::new(14.0, 264.0, W - 28.0, 130.0);
const APP: f32 = 30.0;

fn pick(i: usize) -> Rect {
    Rect::new(10.0, CARDS[i].y + CARDS[i].h - 40.0, W - 20.0, 30.0)
}
fn device(i: usize) -> Rect {
    Rect::new(6.0, TOP + 6.0 + i as f32 * 33.0, W - 12.0, 33.0)
}
/// How much longer the apps are than their box, when the mouse is over their card.
pub fn apps_over(v: &sound::View, x: f32, y: f32) -> f32 {
    if CARDS[2].has(x, y) { too_long(v) } else { 0.0 }
}
fn too_long(v: &sound::View) -> f32 {
    (v.apps.len() as f32 * APP - 6.0 - APPS.h).max(0.0)
}
pub(super) fn app_line(v: &sound::View, i: usize) -> (f32, f32, f32) {
    (APPS.x + 66.0, APPS.y + 12.0 + i as f32 * APP - v.scroll, if too_long(v) > 0.0 { 70.0 - BAR } else { 70.0 })
}
fn seen(line: (f32, f32, f32)) -> bool {
    line.1 >= APPS.y + 6.0 && line.1 <= APPS.y + APPS.h - 6.0
}

pub(super) fn parts(v: &sound::View) -> Vec<(Target, Rect)> {
    let mut l: Vec<_> = (0..v.apps.len()).filter(|i| seen(app_line(v, *i))).map(|i| (Target::App(i), grip(app_line(v, i)))).collect();
    match v.menu {
        // shortcut: more than five devices are cut off at the cards' end, make it scroll if anyone has them
        Some(m) => l.extend((0..v.devices[m].len().min(5)).map(|i| (Target::Device(i), device(i)))),
        None => l.extend([(Target::Volume, grip(VOLUME)), (Target::Pick(0), pick(0)), (Target::Pick(1), pick(1))]),
    }
    l
}

impl Scene {
    pub(super) fn tall_sound(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), f: &Facts, t: &Touch) -> Result<()> {
        let (v, plain, bold) = (&f.sound, font(13.0, 400), font(13.0, 600));
        let digits = Font { tabular: true, ..bold };
        let cards = CARDS.map(|c| s.snap_rect(moved(c, x, y)));
        for c in cards {
            panel(kit, s, c, 17.0)?;
        }
        let head = |i: usize| cards[i].y + 10.0;
        s.text(kit, "Speaker", bold, x + 14.0, head(0), 0.0, 100.0, false, WHITE)?;
        let loud = if f.muted { "Muted".into() } else { format!("{:.0}%", f.vol * 100.0) };
        self.to_right(kit, s, &loud, digits, x + W - 14.0, head(0), 0.0, WHITE)?;
        s.icon(kit, SPEAKER_LOW, Rect::new(x + 14.0, y + VOLUME.1 - 8.5, 17.0, 17.0), S, SOFT)?;
        slider(kit, s, (x + VOLUME.0, y + VOLUME.1, VOLUME.2), f.vol, t.hover[Target::Volume.index()])?;
        s.text(kit, if f.mic_off { "Mic muted" } else { "Mic on" }, bold, x + 14.0, head(1), 0.0, 100.0, false, if f.mic_off { Rgba(255.0, 107.0, 97.0, 1.0) } else { WHITE })?;
        self.to_right(kit, s, "Ctrl + Alt + K", font(11.5, 400), x + W - 14.0, head(1) + 1.0, 0.0, DIM)?;
        for (i, icon) in [SPEAKER_LOW, MIC].into_iter().enumerate() {
            let b = moved(pick(i), x, y);
            s.fill(s.snap_rect(b), 11.0, black(0.18 + 0.08 * t.hover[Target::Pick(i).index()]))?;
            s.icon(kit, icon, Rect::new(b.x + 10.0, b.y + 8.0, 14.0, 14.0), S, DIM)?;
            let now = v.devices[i].iter().find(|d| d.on).map_or(if v.devices[i].is_empty() { "…" } else { "None" }, |d| &d.name);
            self.say(kit, s, now, plain, b.x + 31.0, b.y + 15.0 - kit.line(plain) / 2.0, b.w - 60.0, WHITE)?;
            s.icon(kit, CHEVRON, Rect::new(b.x + b.w - 23.0, b.y + 8.5, 13.0, 13.0), S, SOFT)?;
        }
        s.text(kit, "Apps", bold, x + 14.0, head(2), 0.0, 100.0, false, WHITE)?;
        let b = moved(APPS, x, y);
        s.push_box(b);
        if v.apps.is_empty() {
            s.text(kit, "No app is playing sound now", plain, b.x, b.y + 4.0, 0.0, b.w, true, DIM)?;
        }
        for (i, a) in v.apps.iter().enumerate() {
            let (lx, ly, w) = app_line(v, i);
            if ly < APPS.y - 12.0 || ly > APPS.y + APPS.h + 12.0 {
                continue;
            }
            let (ly, line) = (y + ly, y + ly - kit.line(plain) / 2.0);
            self.say(kit, s, &a.name, plain, b.x, line, 58.0, WHITE)?;
            slider(kit, s, (x + lx, ly, w), a.vol, t.hover[Target::App(i).index()])?;
            self.to_right(kit, s, &format!("{:.0}%", a.vol * 100.0), digits, x + lx + w + 44.0, line, 0.0, WHITE)?;
        }
        scrollbar(s, b, too_long(v), v.scroll)?;
        s.pop_box();

        // the open list, over the two cards
        let Some(m) = v.menu else { return Ok(()) };
        let all = s.snap_rect(Rect { h: cards[1].y + cards[1].h - cards[0].y, ..cards[0] });
        s.shadow(kit, all, 17.0, false, Shadow { y: 12.0, blur: 30.0, spread: 0.0, color: black(0.35) })?;
        s.fill(all, 17.0, Rgba(30.0, 32.0, 46.0, 0.985))?;
        s.ring(kit, all, 17.0, all.inset(1.0), 16.0, white(0.14))?;
        if v.devices[m].is_empty() {
            return s.text(kit, "No devices", plain, all.x + 16.0, all.y + 14.0, 0.0, 1000.0, false, DIM);
        }
        for (i, d) in v.devices[m].iter().enumerate().take(5) {
            let b = moved(device(i), x, y);
            s.fill(s.snap_rect(b), 11.0, white(if d.on { 0.12 } else { 0.08 * t.hover[Target::Device(i).index()] }))?;
            self.say(kit, s, &d.name, plain, b.x + 10.0, b.y + 16.5 - kit.line(plain) / 2.0, b.w - 42.0, WHITE)?;
            let dot = s.snap_rect(Rect::new(b.x + b.w - 24.0, b.y + 9.5, 14.0, 14.0));
            if d.on { s.fill(dot, 7.0, MINT)? } else { s.ring(kit, dot, 7.0, dot.inset(1.5), 5.5, DIM)? }
        }
        Ok(())
    }
}