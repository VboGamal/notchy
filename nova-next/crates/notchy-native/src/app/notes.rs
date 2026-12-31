// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Notes and Clipboard tabs, and typing in the island.
use super::*;

impl App {
    pub(super) fn show_lists(&mut self) {
        let v = &mut self.facts.lists;
        (v.notes, v.clips) = (self.lists.notes(), self.lists.clips());
        v.copied.clear();
        v.full = None;
        v.scroll = [v.scroll[0].min(v.notes.len().saturating_sub(3)), v.scroll[1].min(v.clips.len().saturating_sub(3))];
        self.dirty = true;
    }

    /// The keyboard to the island while a note is written, then back to where it was.
    pub(super) fn type_here(&mut self, now: Instant, on: bool) {
        if on == self.facts.lists.typing {
            return;
        }
        (self.facts.lists.typing, self.facts.lists.caret, self.blinked, self.dirty) = (on, on, now, true);
        if self.trial.hidden {
            return;
        }
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let quiet = WS_EX_NOACTIVATE.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex & !quiet } else { ex | quiet });
            let front = GetForegroundWindow();
            if on {
                self.keys_from = front.0 as isize;
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            } else if front == self.hwnd {
                let _ = SetForegroundWindow(HWND(self.keys_from as *mut _));
            }
        }
    }

    pub(super) fn done_noting(&mut self, now: Instant) {
        self.type_here(now, false);
        if std::mem::take(&mut self.noting) {
            (self.pinned, self.hover) = (false, false);
        }
    }

    pub(super) fn put_copy(&mut self, text: &str) -> bool {
        if self.trial.hidden {
            self.sent.push(format!("copy {} letters", text.chars().count()));
            return true;
        }
        // its own copies are not news
        self.lists.known(text.into());
        copy_text(self.hwnd, text).is_ok()
    }

    /// A key while a note is written.
    pub(super) fn key(&mut self, now: Instant, vk: VIRTUAL_KEY) {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let (ctrl, shift) = (held(VK_CONTROL) && !held(VK_MENU), held(VK_SHIFT));
        let form = self.facts.tab == 2;
        if form && self.form_key(now, vk, shift) {
            (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
            return;
        }
        let (f, most) = if form { (&mut self.facts.timer.form.name, DAY_LENGTH) } else { (&mut self.facts.lists.write, NOTE_LENGTH) };
        let back = rtl(&f.text);
        match vk {
            VK_LEFT => f.key(if back { Key::Right } else { Key::Left }, shift),
            VK_RIGHT => f.key(if back { Key::Left } else { Key::Right }, shift),
            VK_HOME => f.key(Key::Home, shift),
            VK_END => f.key(Key::End, shift),
            VK_BACK => f.key(Key::Back, false),
            VK_DELETE => f.key(Key::Delete, false),
            VK_A if ctrl => f.all(),
            VK_V if ctrl => f.insert(&nova_sys::clip::read_text(), most),
            VK_C | VK_X if ctrl && !f.selected().is_empty() => {
                let text = f.text[f.selected()].to_string();
                if vk == VK_X {
                    f.insert("", most);
                }
                self.put_copy(&text);
            }
            VK_ESCAPE => return self.done_noting(now),
            VK_RETURN => {
                let text = f.text.trim().to_string();
                if text.is_empty() {
                    return;
                }
                *f = Default::default();
                self.lists.add(&text, now_ms());
                self.show_lists();
                if self.noting {
                    self.done_noting(now);
                }
            }
            _ => return,
        }
        (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
    }

    /// A key the new day's form takes itself: all but the writing of its name.
    /// shortcut: Tab goes round the name and the date, not to Add (Enter adds), as long as no other button takes keys
    pub(super) fn form_key(&mut self, now: Instant, vk: VIRTUAL_KEY, shift: bool) -> bool {
        let f = &mut self.facts.timer.form;
        match vk {
            VK_ESCAPE => {
                *f = Default::default();
                self.type_here(now, false);
            }
            VK_RETURN => self.add_day(now),
            VK_TAB => f.go((f.at + if shift { 3 } else { 1 }) % 4),
            _ if f.at == 0 => return false,
            VK_LEFT => f.go((f.at - 1).max(1)),
            VK_RIGHT => f.go(f.at + 1),
            VK_UP | VK_DOWN => f.step(vk == VK_UP, unsafe { GetLocalTime() }.wYear as u32),
            VK_BACK | VK_DELETE => f.clear(),
            _ => {}
        }
        true
    }

    pub(super) fn open_clip(&mut self, i: usize) {
        let Some((text, _)) = self.lists.clip(i) else { return };
        let chars = text.chars().count();
        // shortcut: only the first 4000 letters are shown (copying takes all), draw the seen lines alone if more is ever needed
        self.facts.lists.full = Some(lists::Full { at: i, text: text.chars().take(4000).collect::<String>().replace('\r', ""), chars, ..Default::default() });
        self.dirty = true;
    }
}
