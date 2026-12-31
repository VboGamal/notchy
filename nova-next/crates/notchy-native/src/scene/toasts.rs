// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Alerts: volume, a prayer, another app's message, a phone, a goal's rings.
use super::*;

/// An alert's icon, its colour and its words'.
pub(super) fn note_look(f: &Facts) -> (&'static [&'static str], Rgba, Rgba) {
    match f.toast.note {
        Note::Soon => (MOON, GOLD, WHITE),
        Note::Prayer => (MOON, GOLD, GOLD),
        Note::Done => (BELL, ORANGE, ORANGE),
        Note::MicOff => (MIC, ALARM, WHITE),
        Note::MicOn => (MIC, GREEN, WHITE),
        Note::Bright => (SUN, YELLOW, WHITE),
        Note::MicUsed => (MIC, ORANGE, WHITE),
        Note::CamUsed => (CAMERA, GREEN, WHITE),
        Note::Hot | Note::Color | Note::Shot | Note::App => (&[] as &[&str], WHITE, WHITE),
        Note::Charging => (BOLT, GREEN, WHITE),
        Note::Battery => (BOLT, WHITE, WHITE),
        Note::Low => (BOLT, ALARM, WHITE),
        Note::Keys => (KEYS, WHITE, WHITE),
        Note::Caps => (LOCK, YELLOW, WHITE),
        Note::CapsOff => (LOCK, WHITE, WHITE),
        Note::NetOn => (NET, GREEN, WHITE),
        Note::NetOff => (NET_OFF, ALARM, Rgba(255.0, 138.0, 128.0, 1.0)),
        Note::Link => (LINK, SKY, WHITE),
        Note::Meet | Note::MeetNow => (CALENDAR, SKY, WHITE),
        Note::Kickoff | Note::Lineup => (BALL, MINT, WHITE),
        Note::Math => (CALC, AMBER, WHITE),
        Note::Words => (WORDS, SOFT, WHITE),
        Note::Phone => (kind_icon(f.toast.kind), MINT, WHITE),
        Note::Update => (ARRIVE, MINT, WHITE),
        Note::Video => (TICK, MINT, WHITE),
        Note::Volume => (if f.muted || f.vol <= 0.0 { SPEAKER_MUTE } else if f.vol < 0.4 { SPEAKER_LOW } else { SPEAKER }, WHITE, WHITE),
    }
}
/// The stop button of the closed island while the screen is recorded.
pub fn stop_button(r: Rect, side: bool) -> Rect {
    if side { Rect::new(r.x + r.w / 2.0 - 10.0, r.y + r.h - 32.0, 20.0, 20.0) } else { Rect::new(r.x + r.w - 27.0, r.y + r.h / 2.0 - 10.0, 20.0, 20.0) }
}
/// "Video saved": its two buttons, Open and Copy.
pub fn video_buttons(kit: &Kit, r: Rect) -> [Rect; 2] {
    let [open, copy] = ["Open", "Copy"].map(|t| kit.measure(t, PILL) + 24.0);
    let x = r.x + r.w - 7.0 - copy;
    [Rect::new(x - 6.0 - open, r.y + r.h / 2.0 - 11.0, open, 22.0), Rect::new(x, r.y + r.h / 2.0 - 11.0, copy, 22.0)]
}
/// What came from the phone: the last button is the main one (Open, or a text's Copy).
pub fn came_buttons(kit: &Kit, r: Rect, t: &Toast) -> Vec<(&'static str, Rect)> {
    let said: &[&str] = if t.note == Note::Update { &["Update", "Later"] } else if t.kind == Kind::Text && t.size.0 == 0.0 { &["Copy"] } else { &["Open", "Copy"] };
    let mut x = r.x + r.w - 14.0;
    let mut l: Vec<_> = said.iter().map(|b| {
        let w = kit.measure(b, PILL) + 26.0;
        x -= w + 8.0;
        (*b, Rect::new(x + 8.0, r.y + r.h / 2.0 - 15.0, w, 30.0))
    }).collect();
    l.reverse();
    l
}
pub(super) fn kind_icon(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Text => WORDS,
        Kind::Photo => PHOTO,
        Kind::Video => CAMERA,
        Kind::File => PAGE,
    }
}
/// The button in the Clipboard tab.
pub(super) fn phone_pill(kit: &Kit, x: f32, missed: bool) -> Rect {
    let w = kit.measure(BOTH_WAYS, PHONE_FONT) + 39.0;
    Rect::new(x + 428.0 - w, if missed { 98.5 } else { 52.5 }, w, 25.0)
}
pub(super) const BOTH_WAYS: &str = "Send and receive";
/// "Choose files" beside the phone's code.
pub fn choose_button(kit: &Kit, r: Rect) -> Rect {
    Rect::new(r.x + 152.0, r.y + 99.0, kit.measure(CHOOSE, PILL) + 28.0, 30.0)
}
pub(super) const CHOOSE: &str = "Choose files";
pub(super) const PHONE_FONT: Font = font(12.0, 600);
pub(super) fn stop_look(s: &Surface, b: Rect) -> Result<()> {
    s.fill(b, b.w / 2.0, ALARM)?;
    s.fill(s.snap_rect(Rect::new(b.x + 6.5, b.y + 6.5, 7.0, 7.0)), 1.5, WHITE)
}

impl Scene {
    /// Behind the island: rings in the app's colour, after an alert that matters.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rings(&self, kit: &Kit, s: &Surface, shape: Rect, round: f32, f: &Facts, toast: Layer, t: f32) -> Result<()> {
        let ai = f.ai_shown().filter(|_| toast.opacity <= 0.0).map(|v| ai_look(v).1);
        let c = ai.or(f.toast.color).unwrap_or(if f.toast.note == Note::Hot { ORANGE } else { note_look(f).1 });
        for p in [t - 0.3, t - 0.7].map(|t| t / 0.8).into_iter().filter(|p| *p > 0.0 && *p < 1.0) {
            let (far, wide) = (18.0 * p, 0.5 + 2.5 * (1.0 - p));
            s.ring(kit, shape.inset(-far - wide), round + far + wide, shape.inset(-far), round + far, c.alpha(0.75 * (1.0 - p)))?;
        }
        Ok(())
    }

    /// The team's colours go across the banner; the score comes after them, and its new number turns over.
    pub(super) fn cheer(&self, kit: &Kit, s: &Surface, r: Rect, team: &matches::Side, t: f32) -> Result<()> {
        let colors = if team.colors.len() == 2 { [team.colors[0], team.colors[1]] } else { [MINT, WHITE] };
        let x = r.x - 260.0 + (r.w + 300.0) * ((t - 0.3) / 1.3).clamp(0.0, 1.0);
        for i in 0..6 {
            s.icon(kit, &["M10.4 0H24L13.6 24H0Z"], Rect::new(x + i as f32 * 34.0, r.y - 1.0, 60.0, r.h + 2.0), None, colors[i % 2])?;
        }
        let shown = ((t - 0.55) / 0.2).clamp(0.0, 1.0) * ((1.8 - t) / 0.25).clamp(0.0, 1.0);
        let big = Font { size: 38.0, weight: 800, ..TIME };
        s.text(kit, "GOOOAL!", big, r.x + (r.w - kit.measure("GOOOAL!", big)) / 2.0, r.y + (r.h - kit.line(big)) / 2.0, 0.0, 1000.0, false, WHITE.alpha(shown))
    }

    /// An alert on the screen's side: its icon, how much of it there is, and its value.
    pub(super) fn side_toast(&self, kit: &Kit, s: &Surface, r: Rect, f: &Facts) -> Result<()> {
        let (t, face) = (&f.toast, Font { size: 11.0, ..TIME });
        let bar = matches!(t.note, Note::Volume | Note::Bright | Note::Charging | Note::Battery | Note::Low);
        let value = if t.note == Note::Done { "Done" } else { &t.value };
        let mut y = r.y + (r.h - 39.4 - if bar { 92.0 } else { 0.0 }) / 2.0;
        let b = Rect::new(r.x + 13.5, y, 17.0, 17.0);
        let (icon, tint, _) = note_look(f);
        match t.note {
            Note::Color => s.fill(s.snap_rect(b), 5.0, t.color.unwrap_or(WHITE))?,
            Note::App | Note::Shot if self.pic.is_some() && !t.plain => s.image_rounded(&s.bitmap(self.pic.as_ref().unwrap())?, s.snap_rect(b.inset(-4.0)), 6.0)?,
            Note::App | Note::Shot | Note::Hot => s.icon(kit, BELL, b, S, t.color.unwrap_or(WHITE))?,
            _ => s.icon(kit, icon, b, S, tint)?,
        }
        y += 25.0;
        if bar {
            let b = s.snap_rect(Rect::new(r.x + 19.0, y, 6.0, 84.0));
            s.fill(b, 3.0, white(0.18))?;
            let h = b.h * t.level.clamp(0.0, 1.0);
            s.fill(s.snap_rect(Rect { y: b.y + b.h - h, h, ..b }), 3.0, match t.note { Note::Charging => GREEN, Note::Low => ALARM, _ => WHITE })?;
            y += 92.0;
        }
        s.push_box(r);
        let done = self.middle(kit, s, r, value, face, y, WHITE);
        s.pop_box();
        done
    }

    /// An alert in the notch.
    pub(super) fn toast(&self, kit: &Kit, s: &Surface, r: Rect, f: &Facts, ring: f32) -> Result<()> {
        let (t, face) = (&f.toast, Font { size: 13.0, ..TIME });
        let y = r.y + (r.h - kit.line(face)) / 2.0;
        let (icon, tint, ink) = note_look(f);

        let was = s.turn_about(r.x + 22.5, r.y + r.h / 2.0, ring);
        s.icon(kit, icon, Rect::new(r.x + 14.0, r.y + r.h / 2.0 - 8.5, 17.0, 17.0), S, tint)?;
        s.back(&was);
        if matches!(t.note, Note::Volume | Note::Bright) {
            // the page squeezes the volume's: its class has a meaning of its own there
            let gap = if t.note == Note::Volume { 4.0 } else { 12.0 };
            let b = s.snap_rect(Rect::new(r.x + 31.0 + gap, r.y + r.h / 2.0 - 3.0, 190.0, 6.0));
            s.fill(b, 3.0, white(0.18))?;
            if t.level > 0.0 {
                s.fill(s.snap_rect(Rect { w: b.w * t.level, ..b }), 3.0, MINT)?;
            }
            let x = r.x + 221.0 + 2.0 * gap + (34.0 - kit.measure(&t.value, face)).max(0.0);
            return s.text(kit, &t.value, face, x, y, 0.0, 1000.0, false, WHITE);
        }
        if matches!(t.note, Note::MicUsed | Note::CamUsed) {
            return s.text(kit, &t.label, Font { weight: 500, ..face }, r.x + 38.0, y, 0.0, 242.0, false, WHITE);
        }
        let mid = r.y + r.h / 2.0;
        if t.note == Note::Color {
            let (b, c) = (s.snap_rect(Rect::new(r.x + 14.0, mid - 11.0, 22.0, 22.0)), t.color.unwrap_or(WHITE));
            s.shadow(kit, b, 7.0, false, Shadow { y: 0.0, blur: 14.0, spread: 0.0, color: c })?;
            s.ring(kit, b.inset(-1.0), 8.0, b, 7.0, white(0.3))?;
            s.fill(b, 7.0, c)?;
            let code = Font { mono: true, ..face };
            return s.text(kit, &t.label, code, r.x + 43.0, mid - 7.6, 0.0, r.w - 57.0, false, WHITE);
        }
        if t.note == Note::Shot {
            let w = self.pic.as_ref().map_or(0.0, |p| p.w as f32 / s.k);
            if let Some(p) = &self.pic {
                let b = s.snap_rect(Rect::new(r.x + 14.0, mid - 11.0, w, 22.0));
                s.ring(kit, b.inset(-1.0), 6.0, b, 5.0, white(0.25))?;
                s.image_rounded(&s.bitmap(p)?, b, 5.0)?;
            }
            return s.text(kit, &t.label, face, r.x + 21.0 + w, y, 0.0, 1000.0, false, WHITE);
        }
        if t.note == Note::Video && !t.value.is_empty() {
            for (i, (b, said)) in video_buttons(kit, r).into_iter().zip(["Open", "Copy"]).enumerate() {
                let (back, c) = if i == 0 { (white(0.14), WHITE) } else { (MINT, Rgba(6.0, 38.0, 27.0, 1.0)) };
                s.fill(s.snap_rect(b), 11.0, back)?;
                s.text(kit, said, PILL, b.x + 12.0, y, 0.0, 1000.0, false, c)?;
            }
            return s.text(kit, &t.label, face, r.x + 38.0, y, 0.0, 1000.0, false, WHITE);
        }
        if matches!(t.note, Note::Link | Note::Math | Note::MeetNow) {
            let (back, c) = match t.note {
                Note::Link => (SKY, Rgba(7.0, 18.0, 38.0, 1.0)),
                Note::MeetNow => (GREEN, Rgba(4.0, 33.0, 13.0, 1.0)),
                _ => (AMBER, Rgba(42.0, 26.0, 0.0, 1.0)),
            };
            let w = (kit.measure(&t.value, PILL) + 24.0).max(34.0);
            let b = Rect::new(r.x + r.w - 14.0 - w, mid - 12.0, w, 24.0);
            s.fill(s.snap_rect(b), 12.0, back)?;
            s.text(kit, &t.value, PILL, b.x + 12.0, y, 0.0, 1000.0, false, c)?;
            return s.text(kit, &t.label, Font { weight: 500, ..face }, r.x + 38.0, y, 0.0, b.x - 12.0 - r.x - 38.0, false, WHITE);
        }
        if matches!(t.note, Note::Meet | Note::Kickoff) {
            let w = kit.measure(&t.value, face);
            self.to_right(kit, s, &t.value, face, r.x + r.w - 14.0, y, 0.0, tint)?;
            return s.text(kit, &t.label, Font { weight: 500, ..face }, r.x + 38.0, y, 0.0, r.w - 14.0 - w - 12.0 - 38.0, false, WHITE);
        }
        if t.note == Note::Keys {
            let w = kit.measure(&t.value, PILL);
            let b = Rect::new(r.x + r.w - 14.0 - (w + 16.0).max(30.0), mid - 11.0, (w + 16.0).max(30.0), 22.0);
            s.fill(s.snap_rect(b), 7.0, MINT.alpha(0.2))?;
            self.to_right(kit, s, &t.value, PILL, b.x + (b.w + w) / 2.0, y, 0.0, MINT)?;
            return self.to_right(kit, s, &t.label, face, r.x + 38.0 + kit.measure(&t.label, face), y, 0.0, WHITE);
        }
        if matches!(t.note, Note::Hot | Note::Charging | Note::Battery | Note::Low) {
            s.text(kit, &t.label, face, r.x + if t.note == Note::Hot { 14.0 } else { 38.0 }, y, 0.0, 1000.0, false, WHITE)?;
            self.to_right(kit, s, &t.value, face, r.x + r.w - 47.0, y, 0.0, tint)?;
            if t.note != Note::Hot && t.level > 0.0 {
                s.fill(s.snap_rect(Rect::new(r.x + r.w - 37.2, mid - 3.7, 20.4 * t.level, 7.4)), 2.0, tint)?;
            }
            // the page's battery outline
            let b = s.snap_rect(Rect::new(r.x + r.w - 40.0, r.y + r.h / 2.0 - 6.5, 26.0, 13.0));
            let thin = 1.0 / s.k;
            s.ring(kit, b, 4.5, b.inset(thin), 4.5 - thin, white(0.42))?;
            return s.fill(s.snap_rect(Rect::new(b.x + b.w + 2.0 - thin, b.y + 3.5 + thin, 2.0, 4.0)), 1.0, white(0.42));
        }
        self.to_right(kit, s, &t.label, face, r.x + 38.0 + kit.measure(&t.label, face), y, 0.0, ink)?;
        if matches!(t.note, Note::MicOff | Note::MicOn) {
            let small = Font { size: 12.0, weight: 500, ..face };
            return self.to_right(kit, s, &t.value, small, r.x + r.w - 14.0, r.y + (r.h - kit.line(small)) / 2.0, 0.0, DIM);
        }
        self.to_right(kit, s, &t.value, face, r.x + r.w - 14.0, y, 0.0, if matches!(t.note, Note::Caps | Note::NetOn) { tint } else { WHITE })
    }

    /// The code for the phone's camera, or what came from the phone.
    pub(super) fn from_phone(&self, kit: &Kit, s: &Surface, r: Rect, t: &Toast) -> Result<()> {
        if let Some(code) = &t.code {
            let b = s.snap_rect(Rect::new(r.x + 16.0, r.y + 13.0, 118.0, 118.0));
            s.fill(b, 13.0, WHITE)?;
            // whole pixels a square, so a camera sees sharp ones
            let cell = (b.w * s.k / (qr::N + 7) as f32).floor() / s.k;
            let edge = ((b.w - cell * qr::N as f32) / 2.0 * s.k).round() / s.k;
            for (y, row) in code.iter().enumerate() {
                let dark = |x: usize| x < qr::N && row >> (qr::N - 1 - x) & 1 != 0;
                for x in (0..qr::N).filter(|x| dark(*x) && (*x == 0 || !dark(x - 1))) {
                    let run = (x..).take_while(|x| dark(*x)).count();
                    s.fill(s.snap_rect(Rect::new(b.x + edge + x as f32 * cell, b.y + edge + y as f32 * cell, run as f32 * cell, cell)), 0.0, Rgba(11.0, 12.0, 16.0, 1.0))?;
                }
            }
            let x = r.x + 152.0;
            s.text(kit, &t.label, font(16.0, 650), x, r.y + 20.0, 0.0, 1000.0, false, WHITE)?;
            s.text(kit, "Point the camera at the code.\nSame Wi-Fi as this PC.", font(12.5, 400), x, r.y + 46.0, 18.0, r.w - 168.0, true, SOFT)?;
            let (b, small) = (choose_button(kit, r), font(12.0, 600));
            s.fill(s.snap_rect(b), 10.0, MINT)?;
            let mid = b.y + b.h / 2.0;
            s.text(kit, CHOOSE, PILL, b.x + 14.0, mid - kit.line(PILL) / 2.0, 0.0, 1000.0, false, Rgba(6.0, 38.0, 27.0, 1.0))?;
            let x = b.x + b.w + 14.0;
            s.fill(Rect::new(x, mid - 3.5, 7.0, 7.0), 3.5, MINT)?;
            return s.text(kit, &t.value, small, x + 14.0, mid - kit.line(small) / 2.0, 0.0, r.x + r.w - x - 28.0, false, MINT);
        }
        let mid = r.y + r.h / 2.0;
        let icon = if t.note == Note::Update { ARRIVE } else { kind_icon(t.kind) };
        s.icon(kit, icon, Rect::new(r.x + 16.0, mid - 11.0, 22.0, 22.0), S, MINT)?;
        let buttons = came_buttons(kit, r, t);
        for (i, (said, b)) in buttons.iter().enumerate() {
            let (back, c) = if i + 1 < buttons.len() { (white(0.12), WHITE) } else { (MINT, Rgba(6.0, 38.0, 27.0, 1.0)) };
            s.fill(s.snap_rect(*b), 10.0, back)?;
            s.text(kit, said, PILL, b.x + 13.0, mid - kit.line(PILL) / 2.0, 0.0, 1000.0, false, c)?;
        }
        let (x, room) = (r.x + 50.0, buttons[0].1.x - 12.0 - r.x - 50.0);
        s.text(kit, &t.label, font(14.0, 600), x, mid - 18.5, 0.0, room, false, WHITE)?;
        let small = font(12.0, 400);
        // Arabic starts beside its icon too, as in the list
        if rtl(&t.value) && kit.measure(&t.value, small) <= room {
            return self.to_right(kit, s, &t.value, small, x + kit.measure(&t.value, small), mid + 1.5, 0.0, SOFT);
        }
        s.text(kit, &t.value, small, x, mid + 1.5, 0.0, room, false, SOFT)
    }

    /// The glass of a notification, `on` of it: a shade for the words, the app's light behind its icon and
    /// the shine of a thick edge. It lies on the island itself, so it reaches the edge while the words are
    /// still on their way.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn note_glass(kit: &Kit, s: &Surface, r: Rect, shape: Rect, round: f32, t: &Toast, on: f32) -> Result<()> {
        let c = t.color.unwrap_or(MINT);
        let white = |a: f32| white(a * on);
        let icon = if t.arabic() { r.x + r.w - 44.0 } else { r.x + 44.0 };
        s.fill(shape, round, Rgba(8.0, 10.0, 18.0, 0.14 * on))?;
        s.radial(shape, round, (icon, r.y + 46.0), (190.0, 120.0), &[(0.0, c.alpha(0.34)), (1.0, c.alpha(0.0))], on)?;
        s.linear(shape, round, r, 180.0, &[(0.0, white(0.08)), (0.45, white(0.0)), (0.75, white(0.0)), (1.0, white(0.08))])?;
        // the light goes round the rim: bright in two corners, almost gone between them
        let (from, to) = ((r.x, r.y + r.h), (r.x + r.w, r.y));
        // (in thin steps, so it fades inwards without a line of its own)
        for w in [7.0, 5.5, 4.0, 2.5] {
            s.rim_line(kit, shape, round, w, from, to, &[(0.0, white(0.05)), (0.3, white(0.0)), (0.7, white(0.0)), (1.0, white(0.04))])?;
        }
        s.rim_line(kit, shape, round, 1.4, from, to, &[(0.0, white(0.85)), (0.28, white(0.18)), (0.72, white(0.18)), (1.0, white(0.7))])
    }

    /// Another app's notification: its icon in a frame, who and what, and a button. An Arabic one is laid
    /// out from the right.
    pub(super) fn notification(&self, kit: &Kit, s: &Surface, r: Rect, t: &Toast, came: Option<f32>) -> Result<()> {
        let c = t.color.unwrap_or(MINT);
        let arabic = t.arabic();
        // a box `w` wide that starts `x` from the side the reading starts at
        let place = |x: f32, w: f32| if arabic { r.x + r.w - x - w } else { r.x + x };
        // the frame and the icon in it
        let frame = s.snap_rect(Rect::new(place(13.0, 62.0), r.y + 15.0, 62.0, 62.0));
        s.fill(frame, 18.0, white(0.10))?;
        s.ring(kit, frame, 18.0, frame.inset(1.0), 17.0, white(0.2))?;
        let (cx, cy) = frame.center();
        // the icon pops up a little and the words rise after it (by whole pixels: they are drawn once)
        let on = |from: f32, curve| came.map_or(1.0, |c| bezier(curve, (c - from) / 0.42));
        let rise = |from: f32| s.snap(7.0 * (1.0 - on(from, crate::motion::OUT)));
        let was = s.scale_about(cx, cy, 0.7 + 0.3 * on(0.06, crate::motion::SPRING));
        match self.pic.as_ref().filter(|_| !t.plain) {
            Some(p) => s.image_rounded(&s.bitmap(p)?, s.snap_rect(Rect::new(cx - 21.0, cy - 21.0, 42.0, 42.0)), 10.0)?,
            None => s.icon(kit, BELL, Rect::new(cx - 14.0, cy - 14.0, 28.0, 28.0), S, c)?,
        }
        s.back(&was);
        let w = t.pill(kit);
        let pill = s.snap_rect(Rect::new(place(r.w - NOTE_END - w, w), r.y + 30.0, w, 32.0));
        s.fill(pill, 16.0, white(0.92))?;
        s.text(kit, &t.value, PILL, pill.x + 16.0, pill.y + (32.0 - kit.line(PILL)) / 2.0, 0.0, 1000.0, false, INK)?;
        // laid out for the size it grows to: its lines stay as they are on the way
        let (now, room) = (r.w - t.around(kit), t.size.0 - t.around(kit));
        if now <= 20.0 {
            return Ok(());
        }
        let x = place(NOTE_X, room);
        let body = if t.full { &t.body } else { &t.short };
        let n = if body.is_empty() { 0.0 } else { kit.lines(body, NOTE_TEXT, room) as f32 };
        let name = kit.line(NOTE_NAME);
        // one or two lines stand in the middle, beside the icon; more go on below
        let y = r.y + (92.0 - name - n.min(2.0) * NOTE_LINE) / 2.0;
        // the name starts where its words do, whichever way it is written
        let w = kit.measure(&t.title, NOTE_NAME).min(room);
        s.push_box(Rect::new(place(NOTE_X, now), r.y, now, r.h));
        let done = s.text(kit, &t.title, NOTE_NAME, if arabic { x + room - w } else { x }, y + rise(0.1), 0.0, w + 0.5, false, WHITE).and_then(|_| s.text(kit, body, NOTE_TEXT, x, y + name + rise(0.16), NOTE_LINE, room, true, if theme::now().is_none() { white(0.88) } else { WHITE }));
        s.pop_box();
        done
    }
}
