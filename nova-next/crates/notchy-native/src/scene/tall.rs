// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What the island opens as on a side of the screen: a small upright panel, the tools in a column at the
//! screen's edge and the chosen one beside them. Each tool has its own file here, with its places
//! (from the tool's own left, and from the panel's top) and its drawing.
use super::*;

mod alerts;
mod clips;
mod clock;
mod games;
mod media;
mod numbers;
mod prayers;
mod volumes;
pub use clips::{line_for, rows, whole_over as text_over};
pub use games::{first, ROWS as GAMES};
pub use volumes::apps_over as sounds_over;

/// Width, height, corner radius.
pub const SIZE: (f32, f32, f32) = (306.0, 452.0, 36.0);
/// A tool's own width, and between which heights it is.
const W: f32 = 214.0;
const TOP: f32 = 48.0;
const END: f32 = 402.0;
const CELL: f32 = 40.0;

/// It is on the screen's right side, or on its left.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct View {
    pub right: bool,
}

fn right(f: &Facts) -> bool {
    f.tall.is_some_and(|v| v.right)
}
/// Where the tool starts in the panel.
fn beside(f: &Facts) -> f32 {
    if right(f) { 14.0 } else { 78.0 }
}
fn column(f: &Facts) -> Rect {
    Rect::new(if right(f) { SIZE.0 - 64.0 } else { 14.0 }, 14.0, 50.0, SIZE.1 - 28.0)
}
/// The gear, the pin and the bell, under the tool.
fn feet(f: &Facts) -> [Rect; 3] {
    [0.0, 1.0, 2.0].map(|i| Rect::new(beside(f) + W - 26.0 - 30.0 * i, SIZE.1 - 40.0, 26.0, 26.0))
}
fn moved(b: Rect, x: f32, y: f32) -> Rect {
    Rect { x: b.x + x, y: b.y + y, ..b }
}

/// A slider of the open tool: its left, its middle and its length.
fn line(f: &Facts, t: Target) -> Option<(f32, f32, f32)> {
    match t {
        Target::Seek => Some(media::BAR_AT),
        Target::Bright => Some(numbers::BRIGHT),
        Target::Volume => Some(volumes::VOLUME),
        Target::App(i) => Some(volumes::app_line(&f.sound, i)),
        _ => None,
    }
}
fn tool_parts(kit: &Kit, f: &Facts) -> Vec<(Target, Rect)> {
    match f.tab {
        1 => prayers::parts(f),
        2 => clock::parts(kit, &f.timer),
        3 => volumes::parts(&f.sound),
        4 => numbers::parts(&f.sys),
        5 | 6 => clips::parts(kit, f.tab == 6, &f.lists),
        MATCHES => f.matches.as_ref().map_or(vec![], |v| games::parts(kit, v)),
        ALERTS => f.inbox.as_ref().map_or(vec![], alerts::parts),
        _ => media::parts(f),
    }
}
/// All that can be pressed, from the panel's own corner; what lies on something else comes before it.
pub fn parts(kit: &Kit, f: &Facts) -> Vec<(Target, Rect)> {
    let (r, tabs) = (column(f), ROW.into_iter().filter(|i| (f.matches.is_some() || *i != MATCHES) && (f.inbox.is_some() || *i != ALERTS)).collect::<Vec<_>>());
    let step = (r.h - 10.0 - CELL) / (tabs.len() - 1) as f32;
    let tabs = tabs.into_iter().enumerate().map(|(n, i)| (Target::Tab(i), Rect::new(r.x + 5.0, r.y + 5.0 + n as f32 * step, CELL, CELL)));
    let feet = [Target::Settings, Target::Keep, Target::Hush].into_iter().zip(feet(f));
    tabs.chain(feet).chain(tool_parts(kit, f).into_iter().map(|(t, b)| (t, moved(b, beside(f), 0.0)))).collect()
}
/// What is under the mouse, in the window's coordinates.
pub fn hit(kit: &Kit, f: &Facts, x: f32, y: f32) -> Option<Target> {
    parts(kit, f).into_iter().find(|(_, b)| b.has(x - (WIN_W - SIZE.0) / 2.0, y)).map(|p| p.0)
}
/// How far along a slider the mouse is, 0..1.
pub fn along(f: &Facts, t: Target, x: f32) -> f32 {
    line(f, t).map_or(0.0, |(at, _, w)| ((x - (WIN_W - SIZE.0) / 2.0 - beside(f) - at) / w).clamp(0.0, 1.0))
}
/// Where the date's calendar opens.
pub fn month(f: &Facts) -> (f32, f32) {
    ((WIN_W - SIZE.0) / 2.0 + beside(f), clock::DATE.y + clock::DATE.h + 2.0)
}
/// Where the mouse is on the open tool.
pub fn over(f: &Facts, x: f32, y: f32) -> (f32, f32) {
    (x - (WIN_W - SIZE.0) / 2.0 - beside(f), y)
}
/// A slider's box for the mouse.
fn grip((x, y, w): (f32, f32, f32)) -> Rect {
    Rect::new(x, y - 9.0, w, 18.0)
}

impl Scene {
    /// `r`: the island as it is now. The panel hangs from the end that is away from the screen's edge.
    pub(super) fn tall(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        let o = (s.snap(if right(f) { r.x } else { r.x + r.w - SIZE.0 }), s.snap((r.h - SIZE.1) / 2.0));
        let x = o.0 + beside(f);
        s.fill(s.snap_rect(moved(column(f), o.0, o.1)), 19.0, black(0.24))?;
        for (target, b) in parts(kit, f) {
            let Target::Tab(i) = target else { continue };
            let (b, h, ink) = (s.snap_rect(moved(b, o.0, o.1)), t.hover[target.index()], fr.tabs[i].ink);
            s.fill(b, 14.0, white(0.12 * h * (1.0 - ink)))?;
            // (the box of the open tab and its icon, as each theme has them)
            s.fill(b, 14.0, theme::paint(white(0.92)).alpha(ink))?;
            let ((cx, cy), k) = (b.center(), 1.0 + 0.12 * h * (1.0 - ink) - 0.1 * t.press[target.index()]);
            s.transform(&about(cx, cy, k, k));
            let icon = [NOTE, MOON, CLOCK, SPEAKER, PULSE, PAGE, CLIP, BALL, BELL][i];
            s.icon(kit, icon, Rect::new(cx - 10.0, cy - 10.0, 20.0, 20.0), S, SOFT.mix(WHITE, h * (1.0 - ink)).mix(INK, ink))?;
            s.transform(&Matrix3x2::identity());
        }
        let turned = f.temp.as_deref() == Some("Volume");
        let (name, small) = (font(19.0, 700), Font { size: 14.5, ..TIME });
        s.text(kit, TAB_NAMES[f.tab], name, x, o.1 + 29.0 - kit.line(name) / 2.0, 0.0, 1000.0, false, WHITE)?;
        // the wheel's volume is said for a moment
        let said = if turned { format!("Volume {}", f.time) } else { f.time.clone() };
        self.to_right(kit, s, &said, small, x + W, o.1 + 29.5 - kit.line(small) / 2.0, 0.0, SOFT)?;
        if let Some(d) = f.temp.as_ref().filter(|_| !turned) {
            let f13 = font(13.0, 600);
            s.text(kit, d, f13, x, o.1 + SIZE.1 - 27.0 - kit.line(f13) / 2.0, 0.0, 1000.0, false, SOFT)?;
        }
        self.top_buttons(kit, s, fr, f, t, feet(f).map(|b| moved(b, o.0, o.1)))?;
        if fr.view == 1.0 {
            return self.tall_tool(kit, s, (x, o.1), fr, f, t);
        }
        // another tool arrives as the open island's tabs do
        s.push_opacity(Rect::new(0.0, 0.0, WIN_W, SIZE.1), fr.view.clamp(0.0, 1.0));
        s.transform(&Matrix3x2 { M32: 8.0 * (1.0 - fr.view), ..Matrix3x2::identity() });
        let done = self.tall_tool(kit, s, (x, o.1), fr, f, t);
        s.transform(&Matrix3x2::identity());
        s.pop();
        done
    }

    fn tall_tool(&mut self, kit: &Kit, s: &Surface, o: (f32, f32), fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        match f.tab {
            1 => self.tall_prayer(kit, s, o, f),
            2 => self.tall_timer(kit, s, o, f, t),
            3 => self.tall_sound(kit, s, o, f, t),
            4 => self.tall_system(kit, s, o, &f.sys, t),
            5 | 6 => self.tall_lists(kit, s, o, f, t),
            MATCHES => f.matches.as_ref().map_or(Ok(()), |v| self.tall_matches(kit, s, o, v, t)),
            ALERTS => f.inbox.as_ref().map_or(Ok(()), |v| self.tall_alerts(kit, s, o, v, t)),
            _ => self.tall_media(kit, s, o, fr, f, t),
        }
    }

    /// One line of words from `x`, cut at `room`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn say(&self, kit: &Kit, s: &Surface, t: &str, f: Font, x: f32, y: f32, room: f32, c: Rgba) -> Result<()> {
        let w = kit.measure(t, f);
        if rtl(t) && w <= room { self.to_right(kit, s, t, f, x + w, y, 0.0, c) } else { s.text(kit, t, f, x, y, 0.0, room, false, c) }
    }
    /// The same in the middle of `room`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn say_mid(&self, kit: &Kit, s: &Surface, t: &str, f: Font, x: f32, y: f32, room: f32, c: Rgba) -> Result<()> {
        self.say(kit, s, t, f, x + (room - kit.measure(t, f)).max(0.0) / 2.0, y, room, c)
    }
}

/// A round button and its icon.
#[allow(clippy::too_many_arguments)]
fn button(kit: &Kit, s: &Surface, b: Rect, icon: &'static [&'static str], size: f32, c: Rgba, h: f32) -> Result<()> {
    s.fill(s.snap_rect(b), b.w / 2.0, FILL_1.alpha(h))?;
    s.icon(kit, icon, b.inset((b.w - size) / 2.0), S, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_inside_the_panel_and_apart() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        for right in [false, true] {
            for (name, f) in crate::shots::tall_states() {
                let f = Facts { tall: Some(View { right }), ..f };
                let all = parts(&kit, &f);
                for (i, (t, b)) in all.iter().enumerate() {
                    assert!(b.x >= 9.0 && b.y >= 9.0 && b.x + b.w <= SIZE.0 - 9.0 && b.y + b.h <= SIZE.1 - 9.0, "{name}: {t:?} {b:?}");
                    // a row holds its own buttons
                    for (o, a) in all[..i].iter().filter(|_| !matches!(t, Target::Row(_) | Target::Missed)) {
                        assert!(a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01, "{name}: {t:?} lies over {o:?}");
                    }
                    let (x, y) = b.center();
                    if !matches!(t, Target::Row(_)) {
                        assert_eq!(hit(&kit, &f, x + (WIN_W - SIZE.0) / 2.0, y), Some(*t), "{name}");
                    }
                    if line(&f, *t).is_some() {
                        assert!((along(&f, *t, x + (WIN_W - SIZE.0) / 2.0) - 0.5).abs() < 0.001 && along(&f, *t, 0.0) == 0.0, "{name}: {t:?}");
                    }
                    // no two that are lit together
                    assert!(all[..i].iter().all(|(o, _)| o.index() != t.index() || matches!(t, Target::FormDate(_))), "{name}: {t:?}");
                }
            }
        }
    }
}