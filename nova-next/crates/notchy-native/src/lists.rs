// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Notes and Clipboard tabs' lists (the page's views/notes.js, nova-services system.rs) and the
//! line of text one writes in.
use nova_core::settings::Store;
use serde_json::{json, Value};

const NOTES: &str = "notes.json";
const PINS: &str = "clips-pinned.json";
const MAX_NOTES: usize = 50;
const MAX_CLIPS: usize = 8;
const MAX_PINS: usize = 10;

/// What came from the phone.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Kind {
    #[default]
    Text,
    Photo,
    Video,
    File,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Clip {
    /// on one line, its first 300 letters
    pub text: String,
    pub pinned: bool,
    /// there is more to see in the full view
    pub long: bool,
    /// it came from the phone
    pub phone: Option<Kind>,
}
/// A clip shown whole.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Full {
    pub at: usize,
    pub text: String,
    pub chars: usize,
    pub scroll: f32,
    pub copied: bool,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    pub notes: Vec<String>,
    /// the notes copied since the list last changed
    pub copied: Vec<usize>,
    pub write: Field,
    pub typing: bool,
    /// the caret's blink
    pub caret: bool,
    pub clips: Vec<Clip>,
    /// the first row in sight, of each list
    pub scroll: [usize; 2],
    pub full: Option<Full>,
    /// what other apps said while the user focused, the newest first: the app and its words
    pub missed: Vec<(String, String)>,
    /// that list is open, and its first row in sight
    pub missed_open: bool,
    pub missed_at: usize,
}

/// A line of text being written: the caret and the other end of what is selected, in bytes.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Field {
    pub text: String,
    pub at: usize,
    pub from: usize,
}
pub enum Key {
    Left,
    Right,
    Home,
    End,
    Back,
    Delete,
}
impl Field {
    pub fn selected(&self) -> std::ops::Range<usize> {
        self.at.min(self.from)..self.at.max(self.from)
    }
    pub fn all(&mut self) {
        (self.from, self.at) = (0, self.text.len());
    }
    /// Puts `s` in place of what is selected, up to `max` letters in all.
    pub fn insert(&mut self, s: &str, max: usize) {
        let r = self.selected();
        let room = max.saturating_sub(self.text.chars().count() - self.text[r.clone()].chars().count());
        let s: String = s.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).take(room).collect();
        self.text.replace_range(r.clone(), &s);
        self.at = r.start + s.len();
        self.from = self.at;
    }
    pub fn key(&mut self, k: Key, shift: bool) {
        let before = |s: &Field| s.text[..s.at].char_indices().next_back().map_or(0, |(i, _)| i);
        let after = |s: &Field| s.text[s.at..].chars().next().map_or(s.at, |c| s.at + c.len_utf8());
        let r = self.selected();
        match k {
            Key::Back | Key::Delete => {
                if r.is_empty() {
                    self.from = if matches!(k, Key::Back) { before(self) } else { after(self) };
                }
                return self.insert("", usize::MAX);
            }
            Key::Left if !shift && !r.is_empty() => self.at = r.start,
            Key::Right if !shift && !r.is_empty() => self.at = r.end,
            Key::Left => self.at = before(self),
            Key::Right => self.at = after(self),
            Key::Home => self.at = 0,
            Key::End => self.at = self.text.len(),
        }
        if !shift {
            self.from = self.at;
        }
    }
}

pub struct Lists {
    store: Store,
    /// each note as it is kept: { text, at }
    notes: Vec<Value>,
    pins: Vec<String>,
    /// in memory only: it may hold anything
    recent: Vec<String>,
    /// which of them came from the phone; a file is there by its whole path
    got: Vec<(String, Kind)>,
    last: String,
}
impl Lists {
    /// The user's own; until this app has any, the current Notchy's (only read).
    pub fn load(store: Store, theirs: Store) -> Lists {
        let list = |v: Value| v.as_array().cloned().unwrap_or_default();
        let found = || crate::timer::theirs("my-notes").and_then(|t| serde_json::from_str(&t).ok());
        let notes = store.load(NOTES).or_else(found).map(list).unwrap_or_default();
        let pins = store.load(PINS).or_else(|| theirs.load(PINS)).map(list).unwrap_or_default();
        let pins = pins.iter().filter_map(|t| t.as_str().map(String::from)).take(MAX_PINS).collect();
        let l = Lists { store, notes, pins, recent: vec![], got: vec![], last: String::new() };
        if !l.store.file(NOTES).exists() {
            l.save();
        }
        l
    }
    fn save(&self) {
        let _ = self.store.save(NOTES, &json!(self.notes));
    }
    pub fn notes(&self) -> Vec<String> {
        self.notes.iter().map(|n| n["text"].as_str().unwrap_or("").into()).collect()
    }
    pub fn add(&mut self, text: &str, at: f64) {
        self.notes.insert(0, json!({ "text": text, "at": at }));
        self.notes.truncate(MAX_NOTES);
        self.save();
    }
    pub fn remove(&mut self, i: usize) {
        if i < self.notes.len() {
            self.notes.remove(i);
            self.save();
        }
    }

    /// The pinned clips first, then the recent ones.
    fn all(&self) -> impl Iterator<Item = (&String, bool)> {
        self.pins.iter().map(|p| (p, true)).chain(self.recent.iter().filter(|c| !self.pins.contains(c)).map(|c| (c, false)))
    }
    pub fn clips(&self) -> Vec<Clip> {
        self.all().map(|(c, pinned)| {
            let phone = self.got.iter().find(|g| g.0 == *c).map(|g| g.1);
            if phone.is_some_and(|k| k != Kind::Text) {
                let name = std::path::Path::new(c).file_name().unwrap_or_default();
                return Clip { text: name.to_string_lossy().into(), phone, ..Default::default() };
            }
            let short: String = c.chars().take(300).collect();
            Clip { text: short.split_whitespace().collect::<Vec<_>>().join(" "), pinned, long: short.len() < c.len() || c.contains('\n'), phone }
        }).collect()
    }
    pub fn clip(&self, i: usize) -> Option<(String, bool)> {
        self.all().nth(i).map(|(t, p)| (t.clone(), p))
    }
    /// From the phone, to the top.
    pub fn arrived(&mut self, text: String, kind: Kind) {
        self.got.retain(|g| g.0 != text);
        self.got.push((text.clone(), kind));
        if !self.pins.contains(&text) {
            self.first(text);
        }
        let all = self.recent.iter().chain(&self.pins);
        let kept: Vec<_> = all.collect();
        self.got.retain(|g| kept.contains(&&g.0));
    }
    /// The file behind a clip.
    pub fn file(&self, i: usize) -> Option<std::path::PathBuf> {
        let (c, _) = self.all().nth(i)?;
        self.got.iter().any(|g| g.0 == *c && g.1 != Kind::Text).then(|| c.into())
    }
    /// What is on the clipboard when the app starts, or was put there by it, is no new copy.
    pub fn known(&mut self, text: String) {
        self.last = text;
    }
    pub fn is_known(&self, text: &str) -> bool {
        self.last == text
    }
    /// A new copy. Whether the list changed.
    pub fn copied(&mut self, text: String) -> bool {
        if text.is_empty() || text == self.last {
            return false;
        }
        self.last = text.clone();
        if text.trim().is_empty() || self.pins.contains(&text) {
            return false;
        }
        self.first(text);
        true
    }
    pub fn first(&mut self, text: String) {
        self.recent.retain(|c| *c != text);
        self.recent.insert(0, text);
        self.recent.truncate(MAX_CLIPS);
    }
    pub fn pin(&mut self, i: usize) {
        let Some((text, pinned)) = self.clip(i) else { return };
        if pinned {
            self.pins.retain(|c| *c != text);
            self.first(text);
        } else {
            self.recent.retain(|c| *c != text);
            self.pins.insert(0, text);
            self.pins.truncate(MAX_PINS);
        }
        let _ = self.store.save(PINS, &json!(self.pins));
    }
    pub fn clear(&mut self) {
        self.recent.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writing() {
        let mut f = Field::default();
        f.insert("ab\nسلام", 500);
        assert_eq!((f.text.as_str(), f.at), ("abسلام", 10));
        f.key(Key::Back, false);
        f.key(Key::Left, false);
        f.key(Key::Left, true);
        f.insert("x", 500);
        assert_eq!(f.text, "abسxا");
        f.key(Key::Home, false);
        f.key(Key::Delete, false);
        assert_eq!((f.text.as_str(), f.at), ("bسxا", 0));
        f.all();
        f.insert("12345", 3);
        assert_eq!((f.text.as_str(), f.selected()), ("123", 3..3));
    }
    #[test]
    fn notes_and_clips_are_kept() {
        let dir = std::env::temp_dir().join(format!("notchy-lists-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join(NOTES), r#"[{"text":"old","at":1}]"#).unwrap();
        let open = || Lists::load(Store::new(dir.clone()), Store::new(dir.join("none")));
        let mut l = open();
        l.add("new", 2.0);
        l.known("before".into());
        assert_eq!([l.copied("before".into()), l.copied("  ".into()), l.copied("a\nb".into()), l.copied("c".into())], [false, false, true, true]);
        l.pin(1);
        assert_eq!(l.clips().iter().map(|c| (c.text.as_str(), c.pinned, c.long)).collect::<Vec<_>>(), [("a b", true, true), ("c", false, false)]);
        l.arrived("C:\\x\\a.jpg".into(), Kind::Photo);
        assert_eq!((l.clips()[1].text.as_str(), l.clips()[1].phone, l.file(1), l.file(0)), ("a.jpg", Some(Kind::Photo), Some("C:\\x\\a.jpg".into()), None));
        l.clear();
        assert_eq!((open().notes(), open().clip(0)), (vec!["new".to_string(), "old".into()], Some(("a\nb".into(), true))));
        let _ = std::fs::remove_dir_all(dir);
    }
}
