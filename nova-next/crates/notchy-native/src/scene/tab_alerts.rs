// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Alerts tab.
use super::*;

/// The Alerts tab: a row's box, by its place in sight.
pub(super) fn inbox_row(x: f32, i: usize, bar: bool) -> Rect {
    Rect::new(x, 82.0 + i as f32 * 48.0, 468.0 - if bar { BAR + 5.0 } else { 0.0 }, 42.0)
}
pub(super) fn inbox_clear(x: f32) -> Rect {
    Rect::new(x + 400.0, 50.0, 68.0, 28.0)
}
pub(super) fn inbox_hit(x0: f32, v: &inbox::View, x: f32, y: f32) -> Option<Target> {
    if v.items.is_empty() {
        return None;
    }
    if inbox_clear(x0).has(x, y) {
        return Some(Target::Clear);
    }
    (v.at..v.items.len().min(v.at + inbox::ROWS)).find(|i| inbox_row(x0, i - v.at, v.last() > 0).has(x, y)).map(Target::Row)
}

impl Scene {
    /// What other apps said, the newest first; a press on one opens its app.
    pub(super) fn inbox(&self, kit: &Kit, s: &Surface, r: Rect, v: &inbox::View, t: &Touch) -> Result<()> {
        let x = r.x + 16.0;
        let small = font(13.0, 400);
        if v.items.is_empty() {
            let b = Rect::new(x, 54.0, 468.0, 190.0);
            s.icon(kit, BELL, Rect::new(x + 222.0, 116.0, 24.0, 24.0), S, DIM)?;
            return self.middle(kit, s, b, "New notifications show up here", small, 150.0, DIM);
        }
        let n = if v.new() > 0 { v.new() } else { v.items.len() };
        let said = n.to_string();
        s.text(kit, &said, font(13.0, 600), x + 4.0, 56.0, 0.0, 1000.0, false, MINT)?;
        let what = if v.new() > 0 { "new" } else if n == 1 { "notification" } else { "notifications" };
        s.text(kit, what, small, x + 8.0 + kit.measure(&said, font(13.0, 600)), 56.0, 0.0, 1000.0, false, SOFT)?;
        let all = font(12.5, 600);
        self.to_right(kit, s, "Clear all", all, x + 464.0, 56.5, 0.0, SOFT.mix(WHITE, t.hover[Target::Clear.index()]))?;
        let name = font(14.0, 600);
        for (i, m) in v.items.iter().enumerate().skip(v.at).take(inbox::ROWS) {
            let b = s.snap_rect(inbox_row(x, i - v.at, v.last() > 0));
            let over = t.hover[Target::Row(i).index()];
            let c = m.color.unwrap_or(MINT);
            s.fill(b, 12.0, white(0.07 + 0.06 * over))?;
            s.ring(kit, b, 12.0, b.inset(1.0), 11.0, white(0.1))?;
            let a = s.snap_rect(Rect::new(b.x + 10.0, b.y + 9.0, 24.0, 24.0));
            match self.apps.get(&m.app).filter(|p| !p.px.is_empty()) {
                Some(p) => s.image_rounded(&s.bitmap(p)?, a, 6.5)?,
                None => s.icon(kit, BELL, a.inset(3.0), S, c)?,
            }
            // how long ago, and in its place under the mouse, Open
            let (w, end) = (kit.measure("Open", PILL) + 24.0, b.x + b.w - 10.0);
            if over < 1.0 {
                self.to_right(kit, s, &m.ago, font(12.0, 400), end - 2.0, b.y + 13.0, 0.0, DIM.alpha(1.0 - over))?;
            }
            if over > 0.0 {
                let p = Rect::new(end - w, b.y + 8.0, w, 26.0);
                s.fill(s.snap_rect(p), 13.0, MINT.alpha(0.95 * over))?;
                s.text(kit, "Open", PILL, p.x + 12.0, p.y + 13.0 - kit.line(PILL) / 2.0, 0.0, 1000.0, false, PLAY_INK.alpha(over))?;
            }
            let (mut at, right) = (b.x + 44.0, end - w - 10.0);
            for (words, f, c, most) in [(&m.title, name, WHITE, if m.words.is_empty() { right - at } else { 190.0 }), (&m.words, WRITTEN, SOFT, right)] {
                let room = most.min(right - at);
                if words.is_empty() || room < 12.0 {
                    continue;
                }
                let (long, y) = (kit.measure(words, f), b.y + (b.h - kit.line(f)) / 2.0);
                if rtl(words) && long <= room {
                    self.to_right(kit, s, words, f, at + long, y, 0.0, c)?;
                } else {
                    s.text(kit, words, f, at, y, 0.0, room, false, c)?;
                }
                at += long.min(room) + 9.0;
            }
        }
        // as the other lists: how much there is, and where these are in it
        let seen = Rect::new(x, 82.0, 468.0, 138.0);
        scrollbar(s, seen, v.last() as f32 * 48.0, v.at as f32 * 48.0)
    }
}
