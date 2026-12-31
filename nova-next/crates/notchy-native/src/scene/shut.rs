// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The closed notch, at the top and on a side.
use super::*;

/// Claude's state: its word, the mark's colour and the word's.
pub(super) fn ai_look(v: ai::View) -> (&'static str, Rgba, Rgba) {
    match v.state {
        ai::State::Working => ("Working", CLAY, WHITE),
        ai::State::Waiting => ("Needs you", YELLOW, YELLOW),
        ai::State::Done => ("Done", MINT, MINT),
    }
}
/// The mark takes a step with each second, as a clock's hand does: a smooth turn would draw all day.
pub(super) fn spark(kit: &Kit, s: &Surface, x: f32, y: f32, v: ai::View, c: Rgba) -> Result<()> {
    let was = s.turn_about(x, y, if v.state == ai::State::Working { (v.secs % 24) as f32 * 0.2618 } else { 0.0 });
    let done = s.icon(kit, SPARK, Rect::new(x - 7.5, y - 7.5, 15.0, 15.0), Some(2.4), c);
    s.back(&was);
    done
}
/// How tall each of the wave's five bars is at `t` seconds (@keyframes eq); None: paused.
pub(super) fn wave(t: Option<f32>) -> [f32; 5] {
    let Some(t) = t else { return [0.22; 5] };
    [(0.9, 0.0), (0.7, 0.3), (1.1, 0.6), (0.8, 0.15), (0.95, 0.45)].map(|(dur, ahead)| {
        let p = ((t + ahead) / dur).fract();
        let e = bezier([0.42, 0.0, 0.58, 1.0], if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 });
        // the way back eases from the top again: the same curve, mirrored
        let e = if p < 0.5 { e } else { 1.0 - bezier([0.42, 0.0, 0.58, 1.0], p * 2.0 - 1.0) };
        0.28 + 0.72 * e
    })
}
/// Where the wave is on the screen's side: four bars there, under the cover.
pub(super) fn side_eq(r: Rect) -> (f32, f32) {
    (r.x + (r.w - 16.0) / 2.0, r.y + r.h / 2.0 + 7.5)
}
/// Where the wave is beside a running timer: between its clock and its time, or under them on a side.
pub(super) fn timer_eq(r: Rect, side: bool) -> ((f32, f32), usize) {
    if side { ((r.x + (r.w - 16.0) / 2.0, r.y + r.h / 2.0 + 27.0), 4) } else { ((r.x + r.w / 2.0 - 10.25, r.y + r.h / 2.0 - 6.5), 5) }
}
/// The wave's bars at full height, and how much of it each has at `t`.
pub(super) fn bars(s: &Surface, x: f32, y: f32, (w, gap, h): (f32, f32, f32), t: Option<f32>) -> [(Rect, f32); 5] {
    let tall = wave(t);
    // each bar as wide as the others, wherever it starts
    std::array::from_fn(|i| (Rect { x: s.snap(x + i as f32 * (w + gap)), w: s.snap(w), ..s.snap_rect(Rect::new(x, y, w, h)) }, tall[i]))
}

impl Scene {
    /// The wave of a still frame drawn without it: where it is, and its bars at `t` when asked to.
    /// They go straight into the pixels: Direct2D keeps its helper threads awake after each drawing,
    /// and for five bars 60 times a second that was most of a core.
    pub fn wave(&self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: Option<f32>) -> Rect {
        let r = Rect { x: s.snap(fr.room().x), ..fr.room() };
        if f.taken() && fr.compact == Layer::IN {
            return Rect::new(r.x, r.y, 0.0, 0.0);
        }
        if f.timer.notch && fr.compact == Layer::IN {
            let ((x, y), n) = timer_eq(if fr.pose.side() { r } else { between(r, f) }, fr.pose.side());
            return self.pills(s, x, y, SMALL, t, n);
        }
        if f.face == Face::Sound && fr.compact == Layer::IN && !fr.pose.side() {
            let r = line_room(song_room(r, f));
            if let Some(t) = t {
                closed::line_over(s, r, f.beat, t);
            }
            return closed::line_box(r);
        }
        if fr.compact == Layer::IN && !fr.pose.side() && f.face.has_room() {
            if f.played == Played::Cover {
                return Rect::new(r.x, r.y, 0.0, 0.0);
            }
            if f.played == Played::Full {
                let r = song_room(r, f);
                if let Some(t) = t {
                    let (x, y) = ((r.x * s.k).round() as i32 + s.at.get().0, (r.y * s.k).round() as i32 + s.at.get().1);
                    let (w, h) = (((r.w * s.k).round() as i32).min(s.w - x), ((r.h * s.k).round() as i32).min(s.h - y));
                    if x >= 0 && y >= 0 && w > 0 && h > 0 {
                        fx::flow(&mut s.pixels_mut()[((y * s.w + x) * 4) as usize..], (w as usize, h as usize, s.w as usize * 4), s.k, behind(s, r, f), f.beat, t, theme::flow_colors());
                    }
                }
                return r;
            }
        }
        let n = if fr.pose.side() && fr.open != Layer::IN && fr.peek != Layer::IN { 4 } else { 5 };
        let ((x, y), size) = if n == 4 { (side_eq(r), SMALL) } else if fr.open == Layer::IN { (Places::new(kit, r, f, &fr.tabs).eq, BIG) } else if fr.peek == Layer::IN { ((r.x + r.w - 49.0, 29.0), BIG) } else { let r = song_room(r, f); ((r.x + r.w - 14.0 - 20.5, r.y + r.h / 2.0 - 6.5), SMALL) };
        self.pills(s, x, y, size, t, n)
    }

    /// The wave's first `n` bars into the pixels, at `t` when asked to, and where they are.
    fn pills(&self, s: &Surface, x: f32, y: f32, size: (f32, f32, f32), t: Option<f32>, n: usize) -> Rect {
        if t.is_some() {
            for (b, k) in bars(s, x, y, size, t).into_iter().take(n) {
                s.pill(Rect { y: b.y + b.h / 2.0 * (1.0 - k), h: b.h * k, ..b }, (b.w / 2.0, 2.0 * k), MINT);
            }
        }
        Rect::new(x, y, 5.0 * size.0 + 4.0 * size.1, size.2)
    }

    /// The System tab's bars over a still picture drawn without them, straight into the pixels as
    /// the wave is. Boost at work goes over it too.
    pub fn bars(&self, kit: &Kit, s: &Surface, fr: &Frame, v: &system::View, hover: f32) -> Result<()> {
        let r = Rect { x: s.snap(fr.room().x), ..fr.room() };
        for b in full_bars(s, r, v).into_iter().filter(|b| b.w > 0.0) {
            s.pill(b, (3f32.min(b.w / 2.0), 2.5), MINT);
        }
        if v.pull.is_none() {
            return Ok(());
        }
        s.begin_over(self.bars_box(s, fr, v));
        let drawn = self.memory(kit, s, r, v, hover);
        s.pop_box();
        s.end().and(drawn)
    }
    /// The part of the picture that is drawn by `bars`.
    pub fn bars_box(&self, s: &Surface, fr: &Frame, v: &system::View) -> Rect {
        let r = Rect { x: s.snap(fr.room().x), ..fr.room() };
        let all = Rect::new(r.x + 16.0, 112.0, 468.0, 96.0);
        if v.pull.is_some() { all.with(pull::pull_box(r)) } else { all }
    }

    pub(super) fn eq(&self, s: &Surface, x: f32, y: f32, size: (f32, f32, f32), t: Option<f32>, n: usize) -> Result<()> {
        for (b, k) in bars(s, x, y, size, t).into_iter().take(n) {
            s.transform(&about(0.0, b.y + size.2 / 2.0, 1.0, k));
            s.fill(b, 2.0, MINT)?;
        }
        s.transform(&Matrix3x2::identity());
        Ok(())
    }

    /// Closed with nothing going on.
    pub(super) fn idle(&self, kit: &Kit, s: &Surface, r: Rect, f: &Facts) -> Result<()> {
        let mid = r.y + r.h / 2.0;
        // the wheel's volume is said in every look
        let face = if f.temp.as_deref() == Some("Volume") { Face::Classic } else { f.face };
        let mood = if f.asleep { Mood::Asleep } else { Mood::Awake };
        match face {
            Face::Black => Ok(()),
            Face::Eyes => closed::eyes(kit, s, r, mood, f.gaze),
            Face::Cat => {
                closed::cat(kit, s, r.x + 12.0, mid, mood)?;
                closed::words(kit, s, r, &f.time, WHITE)
            }
            Face::Sound => closed::line(s, r, 0.0, 0.0),
            Face::Ring => match &f.ring {
                Some((part, c, said)) => {
                    closed::ring(s, r.x + 22.0, mid, *part, *c)?;
                    closed::words(kit, s, r, if said.is_empty() { &f.time } else { said }, WHITE)
                }
                None => closed::words(kit, s, r, &f.time, WHITE),
            },
            Face::Match => match &f.today {
                Some((said, colors)) => {
                    closed::ball(kit, s, r.x + 12.0, mid)?;
                    for (i, c) in colors.iter().enumerate().filter(|_| f.dot <= 0.0) {
                        s.fill(Rect::new(r.x + r.w - 20.0 + i as f32 * 4.0, mid - 6.0, 4.0, 12.0), 0.0, *c)?;
                    }
                    closed::words(kit, s, r, said, WHITE)
                }
                None => {
                    closed::ball(kit, s, r.x + 12.0, mid)?;
                    closed::words(kit, s, r, &f.time, WHITE)
                }
            },
            _ => closed::words(kit, s, r, &f.time, WHITE),
        }
    }

    /// Closed while a song plays: its cover and the wave.
    pub(super) fn compact(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts) -> Result<()> {
        if let Some(t) = f.rec {
            let (mid, font) = (r.y + r.h / 2.0, Font { size: 13.5, ..TIME });
            s.fill(Rect::new(r.x + 12.0, mid - 4.5, 9.0, 9.0), 4.5, ALARM)?;
            s.text(kit, &fmt(t as f32), font, r.x + 28.0, mid - kit.line(font) / 2.0, 0.0, 1000.0, false, WHITE)?;
            return stop_look(s, stop_button(r, false));
        }
        if f.timer.notch {
            let (c, font) = (phase_color(f.timer.phase), Font { size: 13.5, ..TIME });
            let t = fmt(f.timer.left.ceil());
            if f.face == Face::Ring {
                closed::ring(s, r.x + 18.0, r.y + r.h / 2.0, f.timer.part, c)?;
            } else {
                s.icon(kit, CLOCK, Rect::new(r.x + 4.0, r.y + r.h / 2.0 - 9.0, 18.0, 18.0), S, c)?;
            }
            if let Some(t) = fr.wave.filter(|_| f.timer.wave) {
                let ((x, y), n) = timer_eq(r, false);
                self.eq(s, x, y, SMALL, Some(t), n)?;
            }
            return s.text(kit, &t, font, r.x + r.w - 14.0 - kit.measure(&t, font), r.y + (r.h - kit.line(font)) / 2.0, 0.0, 1000.0, false, c);
        }
        if let Some(m) = f.matches.as_ref().filter(|m| m.live()).map(|m| &m.big) {
            // the crests around the score, and the minute
            let (mid, big, small) = (r.y + r.h / 2.0, Font { size: 15.0, ..TIME }, Font { size: 13.0, ..TIME });
            let (score, y) = (score(m), mid - CREST / 2.0);
            let (x, w) = (r.x + 11.0, kit.measure(&score, big));
            self.crest(s, &m.sides[0].id, x, y, false)?;
            s.text(kit, &score, big, x + CREST + 7.0, mid - kit.line(big) / 2.0, 0.0, 1000.0, false, WHITE)?;
            self.crest(s, &m.sides[1].id, x + CREST + 14.0 + w, y, false)?;
            let end = r.x + r.w - 12.0;
            s.fill(Rect::new(end - kit.measure(&m.clock, small) - 13.0, mid - 3.0, 6.0, 6.0), 3.0, MINT)?;
            return self.to_right(kit, s, &m.clock, small, end, mid - kit.line(small) / 2.0, 0.0, MINT);
        }
        if let Some(v) = f.ai_shown() {
            let (said, c, ink) = ai_look(v);
            let (mid, face, small) = (r.y + r.h / 2.0, Font { size: 13.0, ..TIME }, Font { size: 12.5, weight: 500, ..TIME });
            spark(kit, s, r.x + 20.0, mid, v, c)?;
            s.text(kit, said, face, r.x + 36.0, mid - kit.line(face) / 2.0, 0.0, 1000.0, false, ink)?;
            return if v.state == ai::State::Waiting { Ok(()) } else { self.to_right(kit, s, &fmt(v.secs as f32), small, r.x + r.w - 14.0, mid - kit.line(small) / 2.0, 0.0, DIM) };
        }
        let mid = r.y + r.h / 2.0;
        closed::dot(s, r.x + r.w - closed::DOT_IN, mid, f.dot)?;
        // (`r` is without the dots already)
        let r = song_room(r, &Facts { dot: f.dot, ..Default::default() });
        match f.face {
            Face::Cat => closed::cat(kit, s, r.x + 10.0, mid, Mood::Happy)?,
            Face::Eyes => closed::eyes(kit, s, r, Mood::Happy, 0)?,
            _ => {}
        }
        let a = s.snap_rect(Rect::new(r.x + 10.0, mid - 10.0, 20.0, 20.0));
        if f.face != Face::Cat && !self.art.small.px.is_empty() {
            let [_, small, ..] = self.arts(s, fr.compact != Layer::IN)?;
            s.ring(kit, a.inset(-0.5), 6.5, a, 6.0, white(0.15))?;
            s.image_rounded(&small, a, 6.0)?;
        }
        if f.face == Face::Sound {
            return fr.wave.map_or(Ok(()), |t| closed::line(s, line_room(r), f.beat, t));
        }
        if f.face.has_room() && f.played != Played::Small {
            if f.played == Played::Cover {
                let w = kit.measure(&f.time, TIME);
                return s.text(kit, &f.time, TIME, r.x + r.w - 14.0 - w, r.y + (r.h - kit.line(TIME)) / 2.0, 0.0, 1000.0, false, WHITE);
            }
            // on its way in or out: the same light as a picture
            if let Some(t) = fr.wave {
                let (w, h) = ((r.w * s.k).round() as usize, (r.h * s.k).round() as usize);
                let mut px = [0, 0, 0, 255].repeat(w * h);
                fx::flow(&mut px, (w, h, w * 4), s.k, behind(s, r, f), f.beat, t, theme::flow_colors());
                for p in px.chunks_exact_mut(4) {
                    p[3] = p[0].max(p[1]).max(p[2]);
                }
                let b = s.bitmap(&Pixels { w, h, px })?;
                s.image(&b, Rect::new(r.x, r.y, w as f32 / s.k, h as f32 / s.k), 1.0);
            }
            return Ok(());
        }
        match (fr.wave, f.playing) {
            (None, true) => Ok(()),
            (t, p) => self.eq(s, r.x + r.w - 14.0 - 20.5, r.y + r.h / 2.0 - 6.5, SMALL, t.filter(|_| p), 5),
        }
    }

    /// Closed on the screen's side: the time, the day, the weather, the computer and the next prayer.
    pub(super) fn side_idle(&self, kit: &Kit, s: &Surface, r: Rect, f: &Facts) -> Result<()> {
        let (big, small) = (Font { size: 12.0, ..TIME }, font(10.0, 400));
        let pair = 29.8;
        let v = &f.side;
        let sky = v.sky.zip(f.temp.as_ref());
        let rows = 45.8 + sky.map_or(0.0, |_| 39.0) + v.load.map_or(0.0, |_| 2.0 * (pair + 6.0)) + v.next.as_ref().map_or(0.0, |_| pair + 6.0);
        let mut y = r.y + (r.h - rows) / 2.0;
        self.middle(kit, s, r, f.time.split(' ').next().unwrap_or(""), big, y, WHITE)?;
        self.middle(kit, s, r, &v.day, small, y + 22.0, SOFT)?;
        s.fill(s.snap_rect(Rect::new(r.x + 13.0, y + 42.8, 18.0, 1.0)), 0.0, white(0.16))?;
        y += 51.8;
        if let Some((icon, temp)) = sky {
            s.icon(kit, icon, Rect::new(r.x + 14.0, y, 16.0, 16.0), S, YELLOW)?;
            self.middle(kit, s, r, temp, big, y + 17.0, WHITE)?;
            y += 39.0;
        }
        let pct = |v: f32| format!("{}%", (v * 100.0).round());
        let load = v.load.map(|(c, m)| [("CPU", pct(c), SOFT), ("RAM", pct(m), SOFT)]);
        let next = v.next.as_ref().map(|(n, l)| (n.as_str(), l.clone(), GOLD));
        for (name, value, c) in load.into_iter().flatten().chain(next) {
            self.middle(kit, s, r, name, small, y, c)?;
            self.middle(kit, s, r, &value, big, y + 13.8, WHITE)?;
            y += pair + 6.0;
        }
        Ok(())
    }

    pub(super) fn side_compact(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts) -> Result<()> {
        let mid = r.y + r.h / 2.0;
        if let Some(t) = f.rec {
            let font = Font { size: 11.5, ..TIME };
            s.fill(Rect::new(r.x + r.w / 2.0 - 4.5, r.y + 22.0, 9.0, 9.0), 4.5, ALARM)?;
            self.middle(kit, s, r, &fmt(t as f32), font, mid - 12.0 - kit.line(font) / 2.0, WHITE)?;
            return stop_look(s, stop_button(r, true));
        }
        if f.timer.notch {
            // (the wave under them pushes both up)
            let (c, mid) = (phase_color(f.timer.phase), if f.timer.wave { mid - 10.0 } else { mid });
            s.icon(kit, CLOCK, Rect::new(r.x + 15.0, mid - 26.0, 18.0, 18.0), S, c)?;
            if let Some(t) = fr.wave.filter(|_| f.timer.wave) {
                let ((x, y), n) = timer_eq(r, true);
                self.eq(s, x, y, SMALL, Some(t), n)?;
            }
            return self.middle(kit, s, r, &fmt(f.timer.left.ceil()), Font { size: 11.5, ..TIME }, mid + 10.0, c);
        }
        if let Some(m) = f.matches.as_ref().filter(|m| m.live()).map(|m| &m.big) {
            let (big, small) = (Font { size: 13.0, ..TIME }, Font { size: 11.0, ..TIME });
            let x = r.x + (r.w - CREST) / 2.0;
            self.crest(s, &m.sides[0].id, x, mid - 47.0, false)?;
            self.middle(kit, s, r, &score(m), big, mid - 19.0 - kit.line(big) / 2.0 + 4.0, WHITE)?;
            self.crest(s, &m.sides[1].id, x, mid - 2.0, false)?;
            return self.middle(kit, s, r, &m.clock, small, mid + 26.0, MINT);
        }
        if let Some(v) = f.ai_shown() {
            let (_, c, ink) = ai_look(v);
            spark(kit, s, r.x + r.w / 2.0, mid - 14.0, v, c)?;
            return if v.state == ai::State::Waiting { Ok(()) } else { self.middle(kit, s, r, &fmt(v.secs as f32), Font { size: 11.5, ..TIME }, mid + 6.0, ink) };
        }
        closed::dot(s, r.x + r.w / 2.0, r.y + r.h - 13.0, f.dot)?;
        let a = s.snap_rect(Rect::new(r.x + 12.0, mid - 20.5, 20.0, 20.0));
        if !self.art.small.px.is_empty() {
            let [_, small, ..] = self.arts(s, fr.compact != Layer::IN)?;
            s.ring(kit, a.inset(-0.5), 6.5, a, 6.0, white(0.15))?;
            s.image_rounded(&small, a, 6.0)?;
        }
        let (x, y) = side_eq(r);
        match (fr.wave, f.playing) {
            (None, true) => Ok(()),
            (t, p) => self.eq(s, x, y, SMALL, t.filter(|_| p), 4),
        }
    }
}
