// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Other apps' notifications in the upright panel.
use super::*;

const N: usize = 4;
const FROM: f32 = 82.0;
const CLEAR: Rect = Rect::new(W - 68.0, TOP, 68.0, 26.0);

/// The rows in sight, each with its place in the list.
fn shown(v: &inbox::View) -> Vec<(usize, Rect)> {
    let (len, h) = (v.items.len(), (END - FROM - 24.0) / N as f32);
    let from = first(v.at, len, inbox::ROWS, N);
    let w = if len > N { W - BAR - 4.0 } else { W };
    (from..len.min(from + N)).map(|i| (i, Rect::new(0.0, FROM + (i - from) as f32 * (h + 8.0), w, h))).collect()
}
pub(super) fn parts(v: &inbox::View) -> Vec<(Target, Rect)> {
    if v.items.is_empty() {
        return vec![];
    }
    std::iter::once((Target::Clear, CLEAR)).chain(shown(v).into_iter().map(|(i, b)| (Target::Row(i), b))).collect()
}

impl Scene {
    pub(super) fn tall_alerts(&self, kit: &Kit, s: &Surface, (x, y): (f32, f32), v: &inbox::View, t: &Touch) -> Result<()> {
        let small = font(13.0, 400);
        if v.items.is_empty() {
            s.icon(kit, BELL, Rect::new(x + W / 2.0 - 14.0, y + 180.0, 28.0, 28.0), S, DIM)?;
            return self.say_mid(kit, s, "New notifications show up here", small, x, y + 220.0, W, DIM);
        }
        let n = if v.new() > 0 { v.new() } else { v.items.len() };
        let (said, bold) = (n.to_string(), font(13.0, 700));
        s.text(kit, &said, bold, x, y + 52.0, 0.0, 100.0, false, MINT)?;
        let what = if v.new() > 0 { "new" } else if n == 1 { "notification" } else { "notifications" };
        s.text(kit, what, small, x + 5.0 + kit.measure(&said, bold), y + 52.0, 0.0, 120.0, false, SOFT)?;
        self.to_right(kit, s, "Clear all", font(12.5, 600), x + W, y + 52.5, 0.0, SOFT.mix(WHITE, t.hover[Target::Clear.index()]))?;
        let seen = shown(v);
        for (i, b) in &seen {
            let (m, b, over) = (&v.items[*i], s.snap_rect(moved(*b, x, y)), t.hover[Target::Row(*i).index()]);
            s.fill(b, 13.0, white(0.07 + 0.07 * over))?;
            s.ring(kit, b, 13.0, b.inset(1.0), 12.0, white(0.1))?;
            let a = s.snap_rect(Rect::new(b.x + 10.0, b.y + 9.0, 20.0, 20.0));
            match self.apps.get(&m.app).filter(|p| !p.px.is_empty()) {
                Some(p) => s.image_rounded(&s.bitmap(p)?, a, 5.5)?,
                None => s.icon(kit, BELL, a.inset(2.0), S, m.color.unwrap_or(MINT))?,
            }
            let (name, tiny) = (font(13.5, 600), font(11.0, 500));
            // how long ago, and under the mouse what a press does
            let end = b.x + b.w - 11.0;
            let ago = if over > 0.5 { "Open" } else { &m.ago };
            self.to_right(kit, s, ago, tiny, end, b.y + 12.5, 0.0, if over > 0.5 { MINT } else { DIM })?;
            self.say(kit, s, &m.title, name, b.x + 37.0, b.y + 19.0 - kit.line(name) / 2.0, end - kit.measure(ago, tiny) - 8.0 - b.x - 37.0, WHITE)?;
            let room = b.w - 22.0;
            s.text(kit, &kit.cut(&m.words, small, room, 2), small, b.x + 11.0, b.y + 34.0, 17.0, room, true, SOFT)?;
        }
        let step = (END - FROM + 8.0) / N as f32;
        scrollbar(s, Rect::new(x, y + FROM, W, END - FROM), v.items.len().saturating_sub(N) as f32 * step, seen[0].0 as f32 * step)
    }
}