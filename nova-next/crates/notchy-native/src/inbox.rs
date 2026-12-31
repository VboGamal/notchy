// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Other apps' notifications that came while the island runs: the Alerts tab's list, and how many
//! are new on the closed notch. In memory only, gone when the app ends.
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::paint::Rgba;

const MOST: usize = 50;
/// how much of a message is kept: its row shows less
const LONG: usize = 200;
/// How long the number stays on the closed notch after the last one came.
const COUNT_FOR: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub words: String,
    pub color: Option<Rgba>,
    /// "now", "12 min"
    pub ago: String,
    /// it came since the tab was last left
    pub new: bool,
    at: f64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    /// the newest first
    pub items: Vec<Item>,
    /// the first row in sight
    pub at: usize,
}
impl View {
    pub fn new(&self) -> usize {
        self.items.iter().filter(|i| i.new).count()
    }
}

/// The number on the closed notch: how many nobody has seen, and until when it stays.
#[derive(Default)]
pub struct Count {
    /// each one's number and app
    unseen: Vec<(u32, String)>,
    until: Option<Instant>,
}
impl Count {
    pub fn came(&mut self, now: Instant, id: u32, app: &str) {
        self.read(&[id]);
        self.unseen.push((id, app.into()));
        if self.unseen.len() > MOST {
            self.unseen.remove(0);
        }
        self.until = Some(now + COUNT_FOR);
    }
    pub fn seen(&mut self) {
        *self = Count::default();
    }
    /// These were seen, here or in their own app.
    pub fn read(&mut self, ids: &[u32]) {
        self.unseen.retain(|(id, _)| !ids.contains(id));
    }
    /// All of the same app: opened from one of them, it shows the others too.
    pub fn beside(&self, id: u32) -> Vec<u32> {
        let app = self.unseen.iter().find(|u| u.0 == id).map(|u| &u.1);
        self.unseen.iter().filter(|u| Some(&u.1) == app).map(|u| u.0).chain([id]).collect()
    }
    /// What the notch shows now; 0 is nothing. Once its time is over the next one starts from 1.
    pub fn shown(&mut self, now: Instant) -> usize {
        if self.until.is_some_and(|t| now >= t) {
            self.seen();
        }
        self.unseen.len()
    }
}

fn ago(ms: f64) -> String {
    let min = (ms / 60e3).max(0.0) as u64;
    match min {
        0 => "now".into(),
        1..60 => format!("{min} min"),
        60..1440 => format!("{} h", min / 60),
        _ => format!("{} d", min / 1440),
    }
}

pub fn color(v: &Value) -> Option<Rgba> {
    let c: Vec<f32> = v["rgb"].as_array()?.iter().filter_map(|c| c.as_f64()).map(|c| c as f32).collect();
    if let [r, g, b] = c[..] { Some(Rgba(r, g, b, 1.0)) } else { None }
}

impl View {
    pub fn add(&mut self, v: &Value, ms: f64) {
        let s = |k: &str| v[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONG).collect::<String>();
        let (app, title) = (s("app"), s("title"));
        let id = v["id"].as_u64().unwrap_or(0) as u32;
        self.items.retain(|i| i.id != id);
        self.items.insert(0, Item { id, title: if title.is_empty() { app.clone() } else { title }, app, words: s("body"), color: color(v), ago: "now".into(), new: true, at: ms });
        self.items.truncate(MOST);
        // the rows someone looks at stay where they are
        self.at = if self.at > 0 { self.at + 1 } else { 0 }.min(self.last());
    }
    /// The last first row.
    pub fn last(&self) -> usize {
        self.items.len().saturating_sub(ROWS)
    }
    pub fn scroll(&mut self, down: bool) {
        self.at = if down { (self.at + 1).min(self.last()) } else { self.at.saturating_sub(1) };
    }
    /// Says how long ago each came; true when one of them changed.
    pub fn tell(&mut self, ms: f64) -> bool {
        let mut changed = false;
        for i in &mut self.items {
            let t = ago(ms - i.at);
            changed |= t != i.ago;
            i.ago = t;
        }
        changed
    }
    pub fn old(&mut self) {
        self.items.iter_mut().for_each(|i| i.new = false);
    }
    /// The number says these were seen: they stay in the list, but aren't new.
    pub fn read(&mut self, ids: &[u32]) {
        self.items.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.new = false);
    }
}
pub const ROWS: usize = 3;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_list() {
        let mut v = View::default();
        for i in 0..60 {
            v.add(&json!({ "id": i, "app": "WhatsApp", "title": if i == 59 { "" } else { "Sara" }, "body": "one\n two", "rgb": [1, 2, 3] }), 0.0);
        }
        assert_eq!((v.items.len(), v.items[0].id, v.items[0].title.as_str(), v.items[1].title.as_str(), v.items[0].words.as_str(), v.new()), (50, 59, "WhatsApp", "Sara", "one two", 50));
        v.scroll(true);
        v.add(&json!({ "id": 60 }), 0.0);
        assert_eq!((v.at, v.last()), (2, 47));
        (0..99).for_each(|_| v.scroll(true));
        assert_eq!(v.at, 47);
        // the same one again is not a second row
        v.add(&json!({ "id": 60, "title": "Again" }), 0.0);
        assert_eq!((v.items.len(), v.items[0].title.as_str()), (50, "Again"));
        assert!(!v.tell(59e3) && v.tell(12.0 * 60e3) && v.items[0].ago == "12 min");
        assert_eq!([ago(3.0 * 3600e3), ago(50.0 * 3600e3), ago(-5.0)], ["3 h", "2 d", "now"]);
        v.old();
        assert_eq!(v.new(), 0);
    }

    #[test]
    fn the_number_goes_after_a_while() {
        let (t, mut c) = (Instant::now(), Count::default());
        assert_eq!(c.shown(t), 0);
        c.came(t, 1, "Mail");
        c.came(t + COUNT_FOR / 2, 2, "Chat");
        c.came(t + COUNT_FOR / 2, 3, "Chat");
        assert_eq!((c.shown(t + COUNT_FOR), c.shown(t + COUNT_FOR * 2)), (3, 0));
        c.came(t + COUNT_FOR * 2, 4, "Chat");
        assert_eq!(c.shown(t + COUNT_FOR * 2), 1);
    }

    #[test]
    fn what_was_seen_is_not_counted() {
        let (t, mut c) = (Instant::now(), Count::default());
        for (id, app) in [(1, "Mail"), (2, "Chat"), (3, "Chat"), (4, "News"), (4, "News")] {
            c.came(t, id, app);
        }
        assert_eq!(c.shown(t), 4);
        // read under the mouse or in its own app; one that isn't known changes nothing
        c.read(&[1, 9]);
        assert_eq!(c.shown(t), 3);
        // its app was opened: the other one from there was seen too
        c.read(&c.beside(2));
        assert_eq!(c.shown(t), 1);
        c.seen();
        assert_eq!(c.shown(t), 0);
        c.came(t, 5, "Chat");
        assert_eq!(c.shown(t), 1);
    }
}
