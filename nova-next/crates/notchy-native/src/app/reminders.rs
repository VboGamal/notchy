// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Prayer times, the call to prayer, the cards that remind, and the days the user adds.
use super::*;

impl App {
    pub(super) fn load_prayer(&mut self) {
        let adjust = self.features.get()["hijriAdjust"].as_i64().unwrap_or(0);
        self.prayer = Prayer::load(&self.dir, now_ms(), self.features.bool("asrHanafi"), adjust);
    }
    /// The calendar's link as Settings saved it: read from then on, and never before there is one.
    pub(super) fn read_calendar(&mut self) {
        let url = Store::new(self.dir.clone()).load("calendar.json").and_then(|c| c["url"].as_str().map(str::to_string)).unwrap_or_default();
        if url == self.cal_url || self.trial.hidden {
            return;
        }
        match &self.calendar {
            Some(c) => {
                c.set_url(&url);
            }
            None => {
                let c = Calendar::new(self.ctx.clone());
                c.start();
                self.calendar = Some(c);
            }
        }
        self.cal_url = url;
    }

    /// The alert of a prayer's time; with the adhan's sound on, it is there as long as the adhan.
    pub(super) fn call_to_prayer(&mut self, now: Instant, name: &str, at: String) {
        let t = Toast { note: Note::Prayer, stays: true, label: format!("حان الآن موعد صلاة {name}"), value: at, ..Default::default() };
        let file = if self.features.bool("adhanSound") { call::file(name == "الفجر") } else { None };
        self.adhan = file.map(|f| (call::play(&f, self.trial.hidden && std::env::var_os("NT_LOUD").is_none()), t.clone()));
        self.toast(now, t, 9000);
    }
    /// While the adhan plays its alert stays, and comes back after another one: a click on it is what
    /// stops the sound. A file that can't be played leaves the alert its usual time.
    pub(super) fn hear(&mut self, now: Instant) {
        let Some((sound, t)) = &self.adhan else { return };
        let (over, t, shown) = (sound.over(), t.clone(), self.facts.toast.note == Note::Prayer && self.toast_until.is_some());
        if over {
            self.adhan = None;
        } else if shown {
            // no shorter than it already is
            self.toast_until = self.toast_until.max(Some(now + Duration::from_millis(2500)));
        } else if self.toast_until.is_none() {
            self.toast(now, t, 2500);
        }
    }

    /// The Prayer tab's words and the Timer tab's days, worked out only while they are seen.
    pub(super) fn show_times(&mut self) {
        // its own tab was looked at; without that tab, the open island is enough
        if self.mode == Mode::Open && (self.facts.tab == ALERTS || self.facts.inbox.is_none()) {
            self.count.seen();
            self.tell_count(Instant::now());
            if self.facts.inbox.as_mut().is_some_and(|v| v.tell(now_ms())) {
                self.dirty = true;
            }
        }
        if self.facts.tab == 2 && self.mode == Mode::Open {
            let t = unsafe { GetLocalTime() };
            let chips = timer::chips(&self.days, timer::days(t.wYear as i64, t.wMonth as i64, t.wDay as i64));
            let v = &mut self.facts.timer;
            if chips != v.chips {
                v.scroll = v.scroll.min(chips.len().saturating_sub(3));
                (v.chips, self.dirty) = (chips, true);
            }
        }
        if (self.facts.tab == 1 || self.facts.wide) && self.mode == Mode::Open {
            let v = self.prayer.as_ref().map(|p| p.view(now_ms(), self.features.bool("slidePrayer")));
            if v != self.facts.prayer {
                (self.facts.prayer, self.dirty) = (v, true);
            }
        }
    }
    pub(super) fn add_day(&mut self, now: Instant) {
        let Some(day) = self.facts.timer.form.day() else { return };
        self.days.push(day);
        self.days.sort_by(|a, b| a.1.cmp(&b.1));
        timer::save(&self.dir, &self.days);
        self.facts.timer.form = Default::default();
        self.type_here(now, false);
        self.show_times();
        self.dirty = true;
    }
    pub(super) fn open_month(&mut self) {
        if self.month.is_some() {
            return self.close_month();
        }
        let ((x, y), k) = (if self.facts.tall.is_some() { crate::scene::tall::month(&self.facts) } else { form_month(Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1)) }, self.s.k);
        if !self.trial.hidden {
            let mut p = POINT { x: (x * k) as i32, y: (y * k) as i32 };
            let _ = unsafe { ClientToScreen(self.hwnd, &mut p) };
            let at = self.s.at.get();
            (p.x, p.y) = (p.x + at.0, p.y + at.1 - (self.card_up() * k) as i32);
            self.month = month::Month::open(self.hwnd, (p.x, p.y), k, self.facts.timer.form.date);
        }
    }
    /// The keys go back to the form.
    pub(super) fn close_month(&mut self) {
        if self.month.take().is_some() && self.facts.lists.typing {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }

    /// Quiet hours may go past midnight.
    pub(super) fn quiet(&self) -> bool {
        let f = self.features.get();
        let at = |k: &str, d: i64| f[k].as_i64().unwrap_or(d);
        let (t, from, to) = (unsafe { GetLocalTime() }, at("quietFrom", 1380), at("quietTo", 420));
        let m = t.wHour as i64 * 60 + t.wMinute as i64;
        f["quietHours"] == true && if from <= to { m >= from && m < to } else { m >= from || m < to }
    }

    /// The next reminder's time; one already set outlives a restart unless `anew`.
    pub(super) fn schedule(&mut self, anew: bool) {
        let every = self.features.get()["remindEvery"].as_f64().filter(|v| *v > 0.0).unwrap_or(5.0) * 60e3;
        let (file, ms) = (self.dir.join("remind-at.txt"), now_ms());
        let kept = std::fs::read_to_string(&file).ok().and_then(|s| s.trim().parse::<f64>().ok()).filter(|t| !anew && *t > ms && *t - ms <= every);
        self.remind_at = kept.unwrap_or(ms + every);
        let _ = std::fs::write(file, format!("{:.0}", self.remind_at));
    }

    pub(super) fn show_card(&mut self, now: Instant) -> Result<()> {
        let on = |i: &card::Item| self.features.bool(["remindAyah", "remindDhikr", "remindDua"][i.kind as usize]);
        self.bag.retain(on);
        if self.bag.is_empty() {
            let mut all = card::items();
            if all.iter().any(on) {
                all.retain(on);
            }
            // shuffled
            let mut r = now_ms() as u64 | 1;
            for i in (1..all.len()).rev() {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                all.swap(i, (r >> 33) as usize % (i + 1));
            }
            self.bag = all;
        }
        let Some(item) = self.bag.pop() else { return Ok(()) };
        self.lay_card(item)?;
        let whole = self.features.get()["remindFor"].as_f64().filter(|v| *v > 0.0).unwrap_or(30.0) as f32;
        (self.card, self.card_cursor, self.counted) = (Some((whole, whole)), self.cursor(), now);
        (self.facts.copied, self.facts.paused, self.dirty) = (false, false, true);
        Ok(())
    }

    /// The card's words and its height, at the display's scale.
    pub(super) fn lay_card(&mut self, item: card::Item) -> Result<()> {
        let k = self.place.k;
        let left = ((WIN_W - card::WIDTH) / 2.0 * k + 0.001).round() / k;
        let c = Card::new(self.kit_at_rest(), item, k, ((left + 22.0) * k).fract())?;
        self.card_h = c.h;
        self.scene.set_card(Some(c));
        Ok(())
    }

    pub(super) fn hide_card(&mut self) {
        self.card = None;
        // it doesn't spring open under the cursor when the card leaves
        self.hover = false;
        self.schedule(true);
    }

    /// The card's time runs, but not while it is being read; alerts end.
    pub(super) fn count_down(&mut self, now: Instant) {
        let dt = (now - std::mem::replace(&mut self.counted, now)).as_secs_f32();
        let reading = self.active && self.mode == Mode::Card && self.cursor() != self.card_cursor;
        if let Some((left, _)) = &mut self.card {
            if !reading {
                *left -= dt;
            }
            let over = *left <= 0.0;
            if reading != self.facts.paused {
                (self.facts.paused, self.dirty) = (reading, true);
            }
            if over {
                self.hide_card();
            }
        }
        if self.toast_until.is_some_and(|t| now >= t) {
            self.toast_until = None;
        }
        self.look_at_phone(now);
        if self.peek_until.is_some_and(|t| now >= t) {
            self.peek_until = None;
        }
        if self.vol_shown.is_some_and(|t| now >= t) {
            (self.vol_shown, self.dirty) = (None, true);
        }
        if self.oops_until.is_some_and(|t| now >= t) {
            (self.oops_until, self.facts.oops, self.dirty) = (None, None, true);
        }
        if self.boost_until.is_some_and(|t| now >= t) {
            (self.boost_until, self.facts.sys.boost, self.dirty) = (None, system::Boost::Idle, true);
        }
        if self.copied_until.is_some_and(|t| now >= t) {
            (self.copied_until, self.facts.copied, self.dirty) = (None, false, true);
        }
    }
}
