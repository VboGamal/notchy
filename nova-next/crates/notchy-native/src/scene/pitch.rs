// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The two elevens on their pitch, home on the left, and the banner that says they are out.
use super::*;

const DOT: f32 = 17.0;
const NAME: Font = font(9.5, 600);

/// The name on his back.
fn last(name: &str) -> &str {
    match name.split_once(". ") {
        Some((_, l)) => l,
        None if name.chars().count() > 10 => name.rsplit(' ').next().unwrap_or(name),
        None => name,
    }
}
/// How far apart two colours are.
fn apart(a: Rgba, b: Rgba) -> f32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs()
}
/// The colours the two play in here: the second ones of the guests where both are alike.
fn shirts(m: &matches::Match) -> [Rgba; 2] {
    let of = |i: usize, n: usize| m.sides[i].colors.get(n).copied();
    let home = of(0, 0).unwrap_or(MINT);
    let away = of(1, 0).filter(|c| apart(*c, home) > 130.0).or(of(1, 1).filter(|c| apart(*c, home) > 130.0));
    [home, away.unwrap_or(if apart(home, WHITE) > 130.0 { WHITE } else { INK })]
}
/// Where each of an eleven stands, and how wide his name may be. The left back is at the top at home,
/// at the bottom away: each looks at the other's goal.
fn stand(b: Rect, l: &[matches::Player], away: bool) -> Vec<((f32, f32), f32)> {
    let lines = l.iter().map(|p| p.row).max().unwrap_or(0) + 1;
    let (half, from) = (b.w / 2.0, 25.0);
    let step = (half - from - 25.0) / (lines - 1).max(1) as f32;
    let mut out = vec![];
    for line in l.chunk_by(|a, b| a.row == b.row) {
        let n = line.len() as f32;
        for i in 0..line.len() {
            let (dx, y) = (from + step * line[i].row as f32, (i as f32 + 0.5) / n);
            out.push(((if away { b.x + b.w - dx } else { b.x + dx }, b.y + b.h * if away { 1.0 - y } else { y }), (step - 1.0).min(48.0)));
        }
    }
    out
}

impl Scene {
    pub(super) fn pitch(&self, kit: &Kit, s: &Surface, b: Rect, m: &matches::Match, d: &matches::Detail) -> Result<()> {
        let b = s.snap_rect(b);
        s.fill(b, 12.0, Rgba(24.0, 92.0, 52.0, 0.62))?;
        s.push_clip(kit, b, 12.0)?;
        let strip = b.w / 12.0;
        for i in (0..12).step_by(2) {
            s.fill(Rect::new(b.x + i as f32 * strip, b.y, strip, b.h), 0.0, white(0.045))?;
        }
        let (mid, line) = (b.center(), white(0.2));
        s.fill(s.snap_rect(Rect::new(mid.0 - 0.5, b.y, 1.0, b.h)), 0.0, line)?;
        let ring = |r: Rect, round: f32| s.ring(kit, r, round, r.inset(1.0), (round - 1.0).max(0.0), line);
        ring(s.snap_rect(Rect::new(mid.0 - 27.0, mid.1 - 27.0, 54.0, 54.0)), 27.0)?;
        for x in [b.x - 4.0, b.x + b.w - 40.0] {
            ring(s.snap_rect(Rect::new(x, mid.1 - 42.0, 44.0, 84.0)), 2.0)?;
        }
        s.pop();
        for (i, c) in shirts(m).into_iter().enumerate() {
            let (shape, l) = &d.teams[i];
            let small = font(10.5, 600);
            if i == 0 { s.text(kit, shape, small, b.x + 8.0, b.y + 5.0, 0.0, 100.0, false, white(0.75))? } else { self.to_right(kit, s, shape, small, b.x + b.w - 8.0, b.y + 5.0, 0.0, white(0.75))? }
            if l.is_empty() {
                let x = b.x + if i == 0 { 0.0 } else { b.w / 2.0 };
                self.middle(kit, s, Rect::new(x, b.y, b.w / 2.0, b.h), "Not out yet", small, mid.1 - 6.0, white(0.75))?;
                continue;
            }
            let ink = if c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11 > 150.0 { INK } else { WHITE };
            for (p, ((x, y), room)) in l.iter().zip(stand(b, l, i == 1)) {
                let o = s.snap_rect(Rect::new(x - DOT / 2.0, y - 14.0, DOT, DOT));
                s.fill(o.inset(-1.0), DOT / 2.0 + 1.0, black(0.3))?;
                s.fill(o, DOT / 2.0, c)?;
                let number = Font { tabular: true, ..font(9.5, 700) };
                self.middle(kit, s, o, &p.number, number, o.y + (DOT - kit.line(number)) / 2.0, ink)?;
                if p.yellow || p.red {
                    s.fill(s.snap_rect(Rect::new(o.x + DOT - 2.0, o.y - 1.0, 5.0, 7.0)), 1.0, if p.red { ALARM } else { YELLOW })?;
                }
                let said = last(&p.name);
                let w = kit.measure(said, NAME).min(room);
                self.say_mid(kit, s, said, NAME, x - w / 2.0, o.y + DOT + 0.5, w + 0.5, WHITE)?;
            }
        }
        Ok(())
    }

    /// "Line-ups are out": the two crests, who plays and when, and the button that shows them.
    pub(super) fn lineup_out(&self, kit: &Kit, s: &Surface, r: Rect, t: &Toast) -> Result<()> {
        let mid = r.y + r.h / 2.0;
        for (i, id) in t.ids.iter().enumerate() {
            self.crest(s, id, r.x + 16.0 + i as f32 * 23.0, mid - CREST / 2.0, false)?;
        }
        let w = kit.measure("Show", PILL) + 32.0;
        let b = s.snap_rect(Rect::new(r.x + r.w - 16.0 - w, mid - 15.0, w, 30.0));
        s.fill(b, 10.0, MINT)?;
        s.text(kit, "Show", PILL, b.x + 16.0, mid - kit.line(PILL) / 2.0, 0.0, 1000.0, false, Rgba(6.0, 38.0, 27.0, 1.0))?;
        let (x, big, small) = (r.x + 70.0, font(14.5, 650), font(12.0, 500));
        let room = b.x - 12.0 - x;
        s.text(kit, &t.label, big, x, mid - 18.5, 0.0, room, false, WHITE)?;
        s.text(kit, &t.value, small, x, mid + 1.5, 0.0, room, false, white(0.85))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_stands_on_another_or_outside() {
        let b = Rect::new(0.0, 0.0, 456.0, 150.0);
        for shape in [&[1, 4, 3, 3][..], &[1, 4, 2, 3, 1], &[1, 5, 4, 1], &[1, 3, 1, 4, 1, 1], &[1, 10]] {
            let l: Vec<_> = shape.iter().enumerate().flat_map(|(row, n)| (0..*n).map(move |_| matches::Player { row, ..Default::default() })).collect();
            let both: Vec<_> = stand(b, &l, false).into_iter().chain(stand(b, &l, true)).collect();
            assert_eq!(both.len(), 22);
            if shape.contains(&10) {
                continue;
            }
            for (i, ((x, y), w)) in both.iter().enumerate() {
                assert!(x - w / 2.0 >= 0.0 && x + w / 2.0 <= b.w && y - 15.0 >= 0.0 - 1.0 && y + 15.0 <= b.h + 1.0, "{shape:?} {x} {y}");
                for ((ax, ay), aw) in &both[..i] {
                    assert!((x - ax).abs() >= (w + aw) / 2.0 || (y - ay).abs() >= 29.0, "{shape:?}: {x},{y} and {ax},{ay}");
                }
            }
        }
        assert_eq!((last("R. Lewandowski"), last("Pedri"), last("Mohamed El Shenawy")), ("Lewandowski", "Pedri", "Shenawy"));
    }
    #[test]
    fn two_reds_do_not_play_each_other() {
        let (red, dark, white) = (Rgba(200.0, 20.0, 20.0, 1.0), Rgba(190.0, 0.0, 30.0, 1.0), WHITE);
        let m = |a: &[Rgba], b: &[Rgba]| matches::Match { sides: [a, b].map(|c| matches::Side { colors: c.to_vec(), ..Default::default() }), ..Default::default() };
        assert_eq!(shirts(&m(&[red], &[dark, white])), [red, white]);
        assert_eq!(shirts(&m(&[white], &[white])), [white, INK]);
        assert_eq!(shirts(&m(&[], &[])), [MINT, WHITE]);
    }
}
