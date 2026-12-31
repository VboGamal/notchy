// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Sound tab.
use super::*;

/// The cards of the Sound tab: the speakers', the microphone's under it, and the apps'.
pub(super) fn sound_cards(r: Rect) -> [Rect; 3] {
    let (x, h) = (r.x + 16.0, (r.h - 70.0).max(30.0));
    let half = (h - 10.0) / 2.0;
    [Rect::new(x, 54.0, 229.0, half), Rect::new(x, 64.0 + half, 229.0, half), Rect::new(x + 239.0, 54.0, 229.0, h)]
}
pub(super) fn pick_button(cards: &[Rect; 3], i: usize) -> Rect {
    Rect::new(cards[i].x + 12.0, cards[i].center().1 - [2.8, 1.8][i], 205.0, 33.6)
}
/// left, middle, width
pub(super) fn volume_line(cards: &[Rect; 3]) -> (f32, f32, f32) {
    (cards[0].x + 41.0, cards[0].center().1 - 21.79, 124.0)
}
/// The apps' own box, and how much further down they go than it.
pub(super) fn apps_box(card: Rect, n: usize) -> (Rect, f32) {
    let b = Rect::new(card.x + 14.0, card.y + 38.0, 201.0, (card.h - 50.0).max(0.0));
    (b, (n as f32 * 30.0 - 12.0 - b.h).max(0.0))
}
pub(super) fn still_cards() -> [Rect; 3] {
    sound_cards(Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1))
}
/// How far the apps can be scrolled, when the mouse is over them.
pub fn apps_over(v: &sound::View, x: f32, y: f32) -> f32 {
    let card = still_cards()[2];
    if card.has(x, y) { apps_box(card, v.apps.len()).1 } else { 0.0 }
}
pub(super) fn app_line(b: Rect, over: f32, scroll: f32, i: usize) -> (f32, f32, f32) {
    (b.x + 72.0, b.y + 9.0 + i as f32 * 30.0 - scroll, if over > 0.0 { 83.0 - BAR } else { 83.0 })
}
pub(super) fn device_row(cards: &[Rect; 3], i: usize) -> Rect {
    Rect::new(cards[0].x + 6.0, cards[0].y + 6.0 + i as f32 * 33.6, 217.0, 33.6)
}
pub(super) fn sound_hit(r: Rect, v: &sound::View, x: f32, y: f32) -> Option<Target> {
    let cards = sound_cards(r);
    let on = |(lx, ly, w): (f32, f32, f32)| Rect::new(lx, ly - 9.0, w, 18.0).has(x, y);
    let (b, over) = apps_box(cards[2], v.apps.len());
    if b.has(x, y) {
        return (0..v.apps.len()).find(|i| on(app_line(b, over, v.scroll, *i))).map(Target::App);
    }
    if let Some(m) = v.menu {
        return (0..v.devices[m].len()).find(|i| device_row(&cards, *i).has(x, y)).map(Target::Device);
    }
    if on(volume_line(&cards)) {
        return Some(Target::Volume);
    }
    (0..2).find(|i| pick_button(&cards, *i).has(x, y)).map(Target::Pick)
}
/// Where on a slider of the Sound or System tab `x` is, 0..1.
pub fn along_slider(t: Target, v: &sound::View, x: f32) -> f32 {
    let cards = still_cards();
    let (b, over) = apps_box(cards[2], v.apps.len());
    let (left, _, w) = match t {
        Target::App(i) => app_line(b, over, v.scroll, i),
        Target::Bright => bright_line(Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1)),
        _ => volume_line(&cards),
    };
    ((x - left) / w).clamp(0.0, 1.0)
}

impl Scene {
    pub(super) fn sound(&self, kit: &Kit, s: &Surface, r: Rect, f: &Facts, t: &Touch) -> Result<()> {
        let (v, cards) = (&f.sound, sound_cards(r));
        for c in cards {
            panel(kit, s, s.snap_rect(c), 16.0)?;
        }
        let plain = font(13.0, 400);
        let bold = font(13.0, 500);
        let digits = Font { tabular: true, ..bold };
        // the speakers: how loud, and which
        let line = volume_line(&cards);
        s.icon(kit, SPEAKER_LOW, Rect::new(cards[0].x + 12.0, line.1 - 8.5, 17.0, 17.0), S, SOFT)?;
        slider(kit, s, line, f.vol, t.hover[Target::Volume.index()])?;
        let loud = if f.muted { "Muted".into() } else { format!("{:.0}%", f.vol * 100.0) };
        self.to_right(kit, s, &loud, digits, cards[0].x + 217.0, line.1 - 8.8, 0.0, WHITE)?;
        // the microphone
        let y = cards[1].center().1 - 21.8;
        s.icon(kit, MIC, Rect::new(cards[1].x + 12.0, y - 8.5, 17.0, 17.0), S, SOFT)?;
        let (key, small) = ("Ctrl + Alt + K", font(12.0, 400));
        let kw = kit.measure(key, small);
        s.fill(s.snap_rect(Rect::new(cards[1].x + 201.0 - kw, y - 10.0, kw + 16.0, 20.0)), 6.0, FILL_1)?;
        s.text(kit, key, small, cards[1].x + 209.0 - kw, y - 8.0, 0.0, 1000.0, false, SOFT)?;
        s.text(kit, if f.mic_off { "Mic muted" } else { "Mic on" }, plain, cards[1].x + 41.0, y - 8.8, 0.0, 148.0 - kw, false, if f.mic_off { Rgba(255.0, 107.0, 97.0, 1.0) } else { WHITE })?;
        for (i, label) in ["Plays on", "Uses"].into_iter().enumerate() {
            let b = pick_button(&cards, i);
            s.fill(s.snap_rect(b), 12.0, black(0.18 + 0.08 * t.hover[Target::Pick(i).index()]))?;
            s.text(kit, label, plain, b.x + 12.0, b.y + 8.0, 0.0, 1000.0, false, DIM)?;
            let x = b.x + 20.0 + kit.measure(label, plain);
            let now = v.devices[i].iter().find(|d| d.on).map_or(if v.devices[i].is_empty() { "…" } else { "None" }, |d| &d.name);
            s.text(kit, now, bold, x, b.y + 8.0, 0.0, b.x + 172.0 - x, false, WHITE)?;
            s.icon(kit, CHEVRON, Rect::new(b.x + 180.0, b.y + 10.3, 13.0, 13.0), S, SOFT)?;
        }
        // each app's own volume
        s.text(kit, "Apps", font(12.0, 500), cards[2].x + 14.0, cards[2].y + 12.0, 0.0, 1000.0, false, SOFT)?;
        let (b, over) = apps_box(cards[2], v.apps.len());
        s.push_box(b);
        if v.apps.is_empty() {
            s.text(kit, "No app is playing sound now", plain, b.x + 10.0, b.y + 8.0, 0.0, 1000.0, false, DIM)?;
        }
        for (i, a) in v.apps.iter().enumerate() {
            let line = app_line(b, over, v.scroll, i);
            if line.1 < b.y - 9.0 || line.1 > b.y + b.h + 9.0 {
                continue;
            }
            s.text(kit, &a.name, plain, b.x, line.1 - 8.8, 0.0, 64.0, false, WHITE)?;
            slider(kit, s, line, a.vol, t.hover[Target::App(i).index()])?;
            self.to_right(kit, s, &format!("{:.0}%", a.vol * 100.0), digits, line.0 + line.2 + 44.0, line.1 - 8.8, 0.0, WHITE)?;
        }
        scrollbar(s, b, over, v.scroll)?;
        s.pop_box();

        // the open list, over both cards on the left
        let Some(m) = v.menu else { return Ok(()) };
        let all = s.snap_rect(Rect::new(cards[0].x, cards[0].y, 229.0, cards[2].h));
        s.shadow(kit, all, 14.0, false, Shadow { y: 12.0, blur: 30.0, spread: 0.0, color: black(0.35) })?;
        s.fill(all, 14.0, Rgba(30.0, 32.0, 46.0, 0.985))?;
        s.ring(kit, all, 14.0, all.inset(1.0), 13.0, white(0.14))?;
        if v.devices[m].is_empty() {
            return s.text(kit, "No devices", plain, all.x + 16.0, all.y + 14.0, 0.0, 1000.0, false, DIM);
        }
        // shortcut: more than five devices are cut off at the card's end, make it scroll if anyone has them
        s.push_box(Rect::new(cards[0].x, cards[0].y, 229.0, cards[2].h).inset(6.0));
        for (i, d) in v.devices[m].iter().enumerate() {
            let b = device_row(&cards, i);
            s.fill(s.snap_rect(b), 9.0, white(if d.on { 0.12 } else { 0.08 * t.hover[Target::Device(i).index()] }))?;
            s.text(kit, &d.name, plain, b.x + 10.0, b.y + 8.0, 0.0, 173.0, false, WHITE)?;
            let dot = s.snap_rect(Rect::new(b.x + 193.0, b.y + 9.8, 14.0, 14.0));
            if d.on {
                s.ring(kit, dot.inset(-3.0), 10.0, dot, 7.0, Rgba(140.0, 200.0, 255.0, 0.25))?;
                s.fill(dot, 7.0, MINT)?;
            } else {
                s.ring(kit, dot, 7.0, dot.inset(1.5), 5.5, DIM)?;
            }
        }
        s.pop_box();
        Ok(())
    }
}
