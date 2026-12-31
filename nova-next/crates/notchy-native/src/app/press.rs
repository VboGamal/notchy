// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What each button does, the tabs and the menu.
use super::*;

impl App {
    pub(super) fn click(&mut self, now: Instant, t: Target) {
        match t {
            Target::Prev => self.command("prev".into()),
            Target::Next => self.command("next".into()),
            Target::Toggle if self.song.has => {
                self.command("toggle".into());
                // shown at once, and held until the player says the same (it lags about half a second)
                self.song.pos = self.song.now(self.song_at);
                self.song_at = now;
                self.song.playing = !self.song.playing;
                self.play_lock = Some((self.song.playing, now + Duration::from_millis(1800)));
                self.take_song();
            }
            Target::Tab(i) if self.facts.bar.is_some() => self.press_tool(now, i),
            Target::Tab(i) => self.select(now, i),
            Target::Keep => {
                // let go, it closes once the mouse leaves
                (self.facts.kept, self.pinned, self.dirty) = (!self.facts.kept, false, true);
            }
            Target::Hush => self.hush(),
            Target::Preset(i) => self.change(now, |t, _| t.set(PRESETS[i] as f32, None)),
            Target::Focus => self.change(now, |t, len| t.focus(now, len)),
            Target::Reset => self.change(now, |t, _| *t = Timer::default()),
            Target::Minus => self.change(now, |t, _| t.step(now, false)),
            Target::Plus => self.change(now, |t, _| t.step(now, true)),
            Target::Start => self.change(now, |t, _| t.toggle(now)),
            Target::Add => {
                self.facts.timer.form.open = true;
                self.facts.timer.form.go(0);
                self.type_here(now, true);
            }
            Target::FormAdd => self.add_day(now),
            Target::FormMonth => {
                self.facts.timer.form.go(1);
                self.type_here(now, true);
                self.open_month();
            }
            Target::Drop(i) if i < self.days.len() => {
                self.days.remove(i);
                timer::save(&self.dir, &self.days);
                self.show_times();
            }
            Target::Pick(i) => {
                (self.facts.sound.menu, self.dirty) = (Some(i), true);
                self.ask(Ask::Look);
            }
            Target::Device(i) => {
                if let Some(d) = self.facts.sound.menu.take().and_then(|m| self.facts.sound.devices[m].get(i)) {
                    let id = d.id.clone();
                    self.ask(Ask::Default(id));
                }
                self.dirty = true;
            }
            Target::Bell => {
                self.facts.alerts = !self.facts.alerts;
                self.features.set(&json!({ "prayerAlerts": self.facts.alerts }));
                self.dirty = true;
            }
            Target::Boost => self.boost(),
            Target::Close => self.hide_card(),
            Target::Copy => {
                let text = self.scene.card_text();
                if self.trial.hidden {
                    self.sent.push(format!("copy {} letters", text.chars().count()));
                } else if copy_text(self.hwnd, &text).is_err() {
                    return;
                }
                (self.facts.copied, self.copied_until, self.dirty) = (true, Some(now + Duration::from_millis(1600)), true);
            }
            Target::Row(i) if self.facts.tab == ALERTS => {
                if let Some(id) = self.facts.inbox.as_ref().and_then(|v| v.items.get(i)).map(|i| i.id) {
                    self.act(now, Act::App(id));
                    // out of the app's way
                    (self.pinned, self.hover) = (false, false);
                }
            }
            Target::Clear if self.facts.tab == ALERTS => {
                self.facts.inbox = Some(Default::default());
                self.scene.keep_apps(&Default::default());
                self.dirty = true;
            }
            Target::Row(i) if self.facts.tab == 5 => {
                if let Some(t) = self.facts.lists.notes.get(i).cloned() {
                    if self.put_copy(&t) {
                        self.facts.lists.copied.push(i);
                    }
                    self.dirty = true;
                }
            }
            Target::RowEnd(i) if self.facts.tab == 5 => {
                self.lists.remove(i);
                self.show_lists();
            }
            Target::Phone => self.from_phone(now),
            Target::Row(i) if self.lists.file(i).is_some() => self.copy_files(now, &[self.lists.file(i).unwrap()]),
            // from the full view too, the copy goes to the top of the list, which shows again as in the page
            Target::Row(_) | Target::FullCopy => {
                let i = if let Target::Row(i) = t { i } else { self.facts.lists.full.as_ref().map_or(0, |f| f.at) };
                if let Some((text, pinned)) = self.lists.clip(i) {
                    if self.put_copy(&text) && !pinned {
                        self.lists.first(text);
                    }
                    self.show_lists();
                }
            }
            Target::RowEnd(i) if self.lists.file(i).is_some() => self.act(now, Act::Video(self.lists.file(i).unwrap())),
            Target::RowEnd(i) => {
                self.lists.pin(i);
                self.show_lists();
            }
            Target::RowWhole(i) => self.open_clip(i),
            Target::Clear => {
                self.lists.clear();
                self.show_lists();
            }
            Target::Missed => {
                let v = &mut self.facts.lists;
                (v.missed_open, v.missed_at, self.dirty) = (!v.missed_open, 0, true);
            }
            Target::MissedClear => {
                let v = &mut self.facts.lists;
                v.missed.clear();
                (v.missed_open, self.dirty) = (false, true);
            }
            Target::Back => (self.facts.lists.full, self.dirty) = (None, true),
            Target::FullPin => {
                if let Some(f) = self.facts.lists.full.take() {
                    self.lists.pin(f.at);
                    self.show_lists();
                }
            }
            Target::Game(i) => {
                if let Some(v) = self.facts.matches.as_ref().filter(|_| i < 3) {
                    self.matches.open(v, if i == 0 { 0 } else { v.at + i });
                } else {
                    self.matches.turn(i == 3);
                }
                self.show_matches();
            }
            Target::Table(i) => {
                self.matches.press(i);
                self.show_matches();
            }
            Target::Settings => self.open_settings(),
            Target::PopOut => self.pop_out(now),
            _ => {}
        }
    }

    pub(super) fn select(&mut self, now: Instant, tab: usize) {
        let tab = if !self.bar_on() { tab } else if let Some(t) = self.tool(now, Some(tab).filter(|t| *t != 0)) { t } else { return };
        if tab != self.facts.tab {
            self.leave_alerts();
            (self.facts.tab, self.dirty) = (tab, true);
            self.facts.sound.menu = None;
            if tab != 5 {
                self.type_here(now, false);
            }
            self.month = None;
            self.m.tab(now, tab);
            self.sound_at = now - LOOK_EVERY;
            self.show_times();
        }
    }

    pub(super) fn menu(&mut self) {
        match tray::menu(self.hwnd, !self.away, self.place.pose.side(), self.facts.rec.is_some(), self.facts.kept, self.facts.hush) {
            Some(Pick::Mute) => self.hush(),
            Some(Pick::Vertical) => self.stand(!self.place.pose.side()),
            Some(Pick::Show) => self.away = !self.away,
            Some(Pick::Reset) => self.go_home(),
            Some(Pick::Startup) => startup::set(!startup::on()),
            Some(Pick::Toggle) => {
                let _ = unsafe { PostMessageW(Some(self.hwnd), WM_HOTKEY, WPARAM(1), LPARAM(0)) };
            }
            Some(Pick::Settings) => self.open_settings(),
            Some(Pick::Record) => self.record(Instant::now()),
            Some(Pick::Quit) => {
                let _ = unsafe { DestroyWindow(self.hwnd) };
            }
            None => {}
        }
    }
}
