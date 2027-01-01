// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The window's messages: keys, clicks, the wheel, drops, Windows' own.
use super::*;

impl App {
    /// On a keyboard that writes with one of the shortcuts, that one is let go: the letter comes first.
    pub(super) fn share_keys(&mut self) {
        let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
        if layout.is_invalid() || std::mem::replace(&mut self.layout, layout) == layout {
            return;
        }
        for (id, key) in KEYS.into_iter().take(if self.trial.hidden { 1 } else { 4 }) {
            // one that is held already stays
            let _ = unsafe { if writes(key, layout) { UnregisterHotKey(Some(self.hwnd), id) } else { RegisterHotKey(Some(self.hwnd), id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key as u32) } };
        }
    }

    pub(super) fn input(&mut self, m: &MSG) -> Result<()> {
        let now = Instant::now();
        if m.message == WM_LBUTTONDOWN && self.alarm.is_some() {
            self.stop_alarm();
            // "Break over": the press starts the next focus (in the page it only stops the alarm)
            if self.mode == Mode::Toast && self.facts.toast.note == Note::Done && self.facts.toast.stays {
                self.change(now, |t, len| t.begin(now, timer::Phase::Focus, len));
            }
        }
        let spot = self.inward((m.lParam.0 & 0xffff) as i16 as i32, (m.lParam.0 >> 16 & 0xffff) as i16 as i32);
        let at = || spot;
        match m.message {
            WM_LBUTTONDOWN if (self.active || self.touch) && self.hit(at().0, at().1).is_none() => {
                let mut p = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut p);
                    SetCapture(self.hwnd);
                }
                self.press = Some((self.mouse.unwrap_or(p), false));
            }
            WM_MOUSEMOVE if self.drag()? => return Ok(()),
            WM_LBUTTONUP if self.drop(now) => return Ok(()),
            WM_LBUTTONUP if self.on_stop(at().0, at().1) => {
                self.record(now);
                return Ok(());
            }
            // pressed while shut: it opens
            WM_LBUTTONUP if self.touch && !self.active => {
                self.rest = None;
                self.set_active(now, true);
            }
            _ => {}
        }
        match m.message {
            WM_MOUSEMOVE if self.active || self.slide.is_some() => {
                let (x, y) = at();
                if self.seek.is_some() {
                    self.seek = Some(self.along(x));
                    self.dirty = true;
                }
                self.slide_to(now, x);
                let over = self.hit(x, y);
                self.set_over(now, over);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.mode >= Mode::Card => {
                let (x, y) = at();
                self.down = self.hit(x, y);
                if let Some(t) = self.down {
                    self.m.press[t.index()].go(now, 1.0, 0.25, 0.0, SPRING);
                }
                if self.down != Some(Target::FormMonth) {
                    self.close_month();
                }
                if let Some(t @ (Target::Write | Target::FormName)) = self.down {
                    self.type_here(now, true);
                    self.facts.timer.form.go(0);
                    let note = t == Target::Write;
                    let line = if self.facts.tall.is_some() { &crate::scene::tall::line_for(&self.facts, note) } else if note { &WRITE } else { &DAY };
                    let f = if note { &mut self.facts.lists.write } else { &mut self.facts.timer.form.name };
                    if m.message == WM_LBUTTONDBLCLK {
                        f.all();
                    } else {
                        f.at = letter_at(&self.kit, line, f, x);
                        f.from = f.at;
                    }
                    (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
                } else if let Some(Target::FormDate(i)) = self.down {
                    self.type_here(now, true);
                    self.facts.timer.form.go(i);
                    self.dirty = true;
                } else if self.facts.lists.typing && !matches!(self.down, Some(Target::FormMonth | Target::FormAdd)) {
                    self.done_noting(now);
                }
                if matches!(self.down, Some(Target::Volume | Target::App(_) | Target::Bright)) {
                    unsafe { SetCapture(self.hwnd) };
                    self.slide = self.down;
                    self.slide_to(now, x);
                }
                if self.down == Some(Target::Seek) {
                    unsafe { SetCapture(self.hwnd) };
                    self.seek = Some(self.along(x));
                    self.dirty = true;
                }
            }
            WM_LBUTTONUP if self.mode == Mode::Toast && self.facts.toast.note == Note::Update => {
                self.press_update(now, at());
            }
            WM_LBUTTONUP if self.mode == Mode::Toast && self.facts.toast.note == Note::Phone => {
                self.press_phone(now, at());
            }
            WM_LBUTTONUP if self.mode == Mode::Toast && (self.facts.toast.note == Note::Prayer || self.act.is_some()) => {
                (self.toast_until, self.hover) = (None, false);
                if self.facts.toast.note == Note::Prayer {
                    self.adhan = None;
                }
                if let Some(Act::Video(f)) = &self.act {
                    if !self.place.pose.side() && video_buttons(&self.kit, self.island(now))[1].has(at().0, at().1) {
                        let said = if self.trial.hidden || record::copy(self.hwnd, std::slice::from_ref(f)).is_ok() { "Video copied" } else { "Couldn't copy it" };
                        self.toast(now, Toast { note: Note::Video, label: said.into(), ..Default::default() }, 1600);
                        return Ok(());
                    }
                }
                if let Some(a) = self.act.take() {
                    self.act(now, a);
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                self.m.press.iter_mut().for_each(|a| a.go(now, 0.0, 0.25, 0.0, SPRING));
                let down = self.down.take();
                if self.slide.take().is_some() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.send_sound(now);
                } else if let Some(v) = self.seek.take() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.song.pos = v * self.song.dur;
                    self.song_at = now;
                    self.command(format!("seek {:.1}", self.song.pos));
                    self.dirty = true;
                } else if down.is_some() && down == self.hit(x, y) {
                    self.click(now, down.unwrap());
                }
            }
            WM_MOUSEWHEEL if self.tall_wheel(now, (m.wParam.0 >> 16) as i16 as i32) => {}
            WM_MOUSEWHEEL if self.bar_wheel(now, (m.wParam.0 >> 16) as i16 as i32) => {}
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 2 && self.facts.timer.chips.len() > 3 && over_days(self.over_tab().0, self.over_tab().1) => {
                // a day a notch, as the page's row settles
                let v = &mut self.facts.timer;
                let down = ((m.wParam.0 >> 16) as i16) < 0;
                v.scroll = if down { (v.scroll + 1).min(v.chips.len() - 3) } else { v.scroll.saturating_sub(1) };
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 3 && apps_over(&self.facts.sound, self.over_tab().0, self.over_tab().1) > 0.0 => {
                let most = apps_over(&self.facts.sound, self.over_tab().0, self.over_tab().1);
                let v = &mut self.facts.sound;
                // 100 px a notch, as the browser
                v.scroll = (v.scroll - (m.wParam.0 >> 16) as i16 as f32 / 1.2).clamp(0.0, most);
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == ALERTS => {
                if let Some(v) = &mut self.facts.inbox {
                    v.scroll((m.wParam.0 >> 16) as i16 <= 0);
                    self.dirty = true;
                }
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 6 && self.facts.lists.missed_open => {
                let v = &mut self.facts.lists;
                v.missed_at = if (m.wParam.0 >> 16) as i16 > 0 { v.missed_at.saturating_sub(2) } else { (v.missed_at + 2).min(v.missed.len().saturating_sub(6)) };
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 6 && self.facts.lists.full.is_some() => {
                let f = self.facts.lists.full.as_mut().unwrap();
                f.scroll = (f.scroll - (m.wParam.0 >> 16) as i16 as f32 / 1.2).clamp(0.0, whole_over(&self.kit, &f.text));
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == MATCHES && self.over_tab().1 >= 54.0 && self.facts.matches.as_ref().is_some_and(|v| v.game.is_some()) => {
                if let Some(g) = self.facts.matches.as_ref().and_then(|v| v.game.as_ref()).filter(|g| !g.lineups) {
                    self.matches.scroll_game(g, (m.wParam.0 >> 16) as i16 <= 0);
                }
                self.show_matches();
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == MATCHES && self.over_tab().1 >= 54.0 && self.facts.matches.as_ref().is_some_and(|v| v.table.is_some()) => {
                let t = self.facts.matches.as_ref().and_then(|v| v.table.clone()).unwrap_or_default();
                self.matches.scroll(&t, (m.wParam.0 >> 16) as i16 <= 0);
                self.show_matches();
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == MATCHES && self.over_tab().1 >= 54.0 && last_seen(&self.facts) > 0 => {
                let last = last_seen(&self.facts);
                let v = self.facts.matches.as_mut().unwrap();
                v.at = if (m.wParam.0 >> 16) as i16 > 0 { v.at.saturating_sub(1) } else { (v.at + 1).min(last) };
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && matches!(self.facts.tab, 5 | 6) && rows_over(self.facts.tab == 6, &self.facts.lists, self.over_tab().0, self.over_tab().1) > 0 => {
                // the page's 100 px a notch settle on the second row on
                let clips = self.facts.tab == 6;
                let most = rows_over(clips, &self.facts.lists, self.over_tab().0, self.over_tab().1);
                let row = &mut self.facts.lists.scroll[clips as usize];
                *row = if (m.wParam.0 >> 16) as i16 > 0 { row.saturating_sub(2) } else { (*row + 2).min(most) };
                self.dirty = true;
            }
            WM_KEYDOWN if self.facts.lists.typing => self.key(now, VIRTUAL_KEY(m.wParam.0 as u16)),
            WM_CHAR if self.facts.lists.typing => {
                // letters outside the first plane come in two halves
                let unit = m.wParam.0 as u16;
                if (0xD800..0xDC00).contains(&unit) {
                    self.half = unit;
                } else if unit >= 32 && unit != 127 {
                    let text = String::from_utf16_lossy(&[std::mem::take(&mut self.half), unit][if unit >> 10 == 0x37 { 0 } else { 1 }..]);
                    let form = &mut self.facts.timer.form;
                    if self.facts.tab != 2 {
                        self.facts.lists.write.insert(&text, NOTE_LENGTH);
                    } else if form.at == 0 {
                        form.name.insert(&text, DAY_LENGTH);
                    } else if let Some(d) = text.chars().next().and_then(|c| c.to_digit(10)) {
                        form.digit(d);
                    } else if text == "/" || text == "-" {
                        form.go(form.at + 1);
                    }
                    (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
                }
            }
            WM_MOUSEHWHEEL if self.active || self.touch => {
                let next = self.roll.add(now, (m.wParam.0 >> 16) as i16 as i32);
                if let Some(next) = next.filter(|_| self.can_swipe()) {
                    self.skip(now, next);
                }
            }
            WM_MOUSEWHEEL if self.active || self.touch => {
                // one notch is 3%
                if !self.turn(now, Target::Volume, (m.wParam.0 >> 16) as i16 as i32) {
                    return Ok(());
                }
                if self.mode == Mode::Open {
                    // the Sound tab has its own bar
                    self.vol_shown = Some(now + Duration::from_millis(1600)).filter(|_| self.facts.tab != 3);
                } else {
                    // it opens after the bar was seen
                    self.rest = Some(now + Duration::from_millis(600));
                    self.show_volume(now);
                }
            }
            WM_RBUTTONUP => self.menu(),
            WM_HOTKEY if m.wParam.0 == 4 => self.record(now),
            WM_HOTKEY if m.wParam.0 == 3 => self.ask(Ask::Mic),
            WM_HOTKEY if m.wParam.0 == 2 => {
                (self.noting, self.pinned) = (true, true);
                self.select(now, 5);
                self.type_here(now, true);
            }
            WM_HOTKEY => {
                self.keep_open();
                self.warm(MOVE_MS);
            }
            settings::TELL if m.wParam.0 == 0 => self.settle(now),
            settings::TELL if m.wParam.0 == 2 || m.wParam.0 == 3 => self.away = m.wParam.0 == 3,
            settings::TELL if m.wParam.0 == 4 => self.go_home(),
            settings::TELL if m.wParam.0 == 7 => self.show_widgets(),
            settings::TELL if m.wParam.0 == 8 => self.open_settings(),
            settings::TELL if m.wParam.0 == 9 => self.update_now(),
            settings::TELL if m.wParam.0 >= 5 => self.stand(m.wParam.0 == 5),
            settings::TELL => {
                self.ask_glass(now);
                self.show_card(now)?;
            }
            PICKED => {
                let v = m.wParam.0 as u32;
                self.facts.timer.form.date = [v >> 8 & 255, v & 255, v >> 16];
                self.dirty = true;
                self.close_month();
            }
            TRY if self.trial.hidden => match m.wParam.0 {
                1 => {
                    self.ask_glass(now);
                    self.show_card(now)?;
                }
                2 => self.toast(now, Toast { note: Note::Prayer, stays: true, label: "حان الآن موعد صلاة العشاء".into(), value: "6:24 PM".into(), ..Default::default() }, 1500),
                10 => {
                    self.change(now, |t, _| t.end = t.end.map(|_| now + Duration::from_millis(m.lParam.0 as u64)));
                }
                11 => self.told(now, Told::Mic(m.lParam.0 != 0, true)),
                // seven made-up apps play
                13 => self.told(now, Told::Found(self.facts.sound.devices.clone(), (1..8).map(|i| sound::App { pid: i, name: format!("App {i}"), vol: 0.5 }).collect())),
                // the system says the volume is lParam %
                12 => {
                    let line = json!({ "has": self.song.has, "vol": m.lParam.0 as f64 / 100.0, "muted": false });
                    self.system_line(&line)?;
                }
                14 => self.number(now, system::Told::Used([m.lParam.0 & 1, m.lParam.0 & 2].map(|on| if on != 0 { vec!["An app".into()] } else { vec![] }))),
                15 => self.number(now, system::Told::Gpu(0.9, m.lParam.0 as f32)),
                16 => {
                    // made-up copies
                    for i in 0..5 {
                        self.lists.copied(format!("Copy {i}\nand its second line"));
                    }
                    self.show_lists();
                }
                17 => {
                    let body = if m.lParam.0 == 1 { "This message is much longer than the island is wide, so it moves slowly from its start to its end while it is read" } else { "See you at seven" };
                    self.service(now, "app-notify", &json!({ "id": 1, "app": "WhatsApp", "title": "Sara", "body": body, "more": 0, "icon": "", "rgb": [37, 211, 102] }));
                }
                18 => self.system_line(&json!({ "has": m.lParam.0 != 0, "title": format!("Song {}", m.lParam.0), "artist": "Someone", "app": "Spotify.exe", "playing": true, "dur": 200.0 }))?,
                19 => self.service(now, "network", &json!({ "link": "wifi", "internet": m.lParam.0 != 0, "prev": { "link": "wifi", "internet": m.lParam.0 == 0 } })),
                20 => self.system_line(&json!({ "has": self.song.has, "title": self.song.title, "artist": self.song.by, "app": self.song.app, "kl": m.lParam.0 }))?,
                21 => {
                    if let Ok(Some(v)) = nova_services::smartclip::classify(["https://example.com/page", "12*4+1", "#ff7a59"][m.lParam.0 as usize % 3]) {
                        self.smart(now, &v);
                    }
                }
                22 => self.call_to_prayer(now, "العشاء", "6:24 PM".into()),
                // a made-up match, Barcelona with lParam goals
                23 => {
                    let l = self.matches.made_up(now_ms(), m.lParam.0 as u32);
                    self.show_goals(now, l);
                }
                // that match starts in ten minutes (0), or its line-ups are out; 2 presses Show
                34 if m.lParam.0 == 2 => {
                    if let Some(Act::Lineup(id)) = self.act.take() {
                        self.open_lineups(now, id);
                    }
                }
                34 => {
                    if let Some(v) = &self.facts.matches {
                        let what = if m.lParam.0 == 0 { crate::match_alerts::Say::Start(10) } else { crate::match_alerts::Say::Lineup };
                        self.tell_match(now, now_ms(), v.big.clone(), what);
                    }
                }
                24 => self.select(now, MATCHES),
                29 => self.select(now, ALERTS),
                31 => self.click(now, Target::Hush),
                // lParam notifications at once
                30 => {
                    let one = |i: isize| json!({ "id": 100 + i, "app": (["WhatsApp", "Outlook"][i as usize % 2]), "title": (["Sara", "Weekly report"][i as usize % 2]), "body": format!("Message {i}"), "more": 0, "icon": "", "rgb": [37, 211, 102] });
                    let mut v = one(m.lParam.0);
                    v["others"] = (1..m.lParam.0).map(one).collect();
                    self.service(now, "app-notify", &v);
                }
                // the screen is recorded since lParam seconds, or was (-1)
                25 if m.lParam.0 >= 0 => {
                    self.take = Some(Take { file: PathBuf::new(), since: Some(now - Duration::from_secs(m.lParam.0 as u64)), go: None, stopped: false });
                }
                25 => self.recorded(now, record::News::Saved),
                // "Send and receive" is pressed (0), and made-up things come: a photo (1), a text (2), a link (3)
                // Claude works (1), waits (2), is done (3), for 134 s and on
                27 => {
                    let state = [ai::State::Working, ai::State::Waiting, ai::State::Done].get((m.lParam.0 - 1) as usize % 100).copied();
                    self.say_ai(state.map(|state| ai::View { state, secs: 134 + m.lParam.0 as u32 / 100 }));
                }
                // the figures of the process with this id, off the screen; 0: none again
                28 => self.game.1 = (m.lParam.0 != 0).then(|| game::Over::new(self.kit_at_rest(), self.place.k, (-3000, 0), m.lParam.0 as u32).unwrap()),
                26 if m.lParam.0 == 0 => self.from_phone(now),
                // the settings and the film's own files go to the phone
                26 if m.lParam.0 == 4 => {
                    let l = std::fs::read_dir(&self.dir).map_or(vec![], |d| d.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")).take(2).collect());
                    self.to_phone(now, l);
                }
                26 => self.phoned(now, match m.lParam.0 {
                    1 => phone::News::File("IMG_2041.jpg".into(), 2_400_000),
                    2 => phone::News::Text("See you at the station at six".into()),
                    _ => phone::News::Text("https://example.com/recipe".into()),
                }),
                // a browser fills the display (1) or is gone (0); the mouse at x + 65536 y on the screen, or nowhere (-1)
                32 => {
                    let p = self.home.unwrap_or(self.place);
                    self.browser = (m.lParam.0 != 0).then(|| RECT { left: p.left, top: p.top, right: p.left + p.width, bottom: p.top + (p.work.1 * p.k) as i32 });
                }
                33 => self.mouse = (m.lParam.0 >= 0).then(|| POINT { x: (m.lParam.0 & 0xffff) as i32, y: (m.lParam.0 >> 16) as i32 }),
                n => self.select(now, n - 3),
            },
            MOVED => {
                (self.place, self.home, self.line, self.wings) = (Place::load(&self.dir), None, false, None);
                self.land();
                self.reshape();
                self.rescale()?;
            }
            WM_DROPFILES => {
                let files = dropped(m.wParam);
                self.to_phone(now, files);
            }
            MENU => self.menu(),
            WOKE => self.catch_up(),
            TASKBAR if !self.trial.hidden => tray::add(self.hwnd, &self.dir),
            _ => {}
        }
        Ok(())
    }
}
