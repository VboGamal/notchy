// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The reminder card's words (views/reminders.js): a verse, dhikr or du'a in the Qur'an font, sized to
//! fit, its lines evened out, the ornaments in the card's colour.
use std::ops::Range;

use windows::{
    core::{Interface, Result, HSTRING},
    Win32::Graphics::DirectWrite::*,
};

use crate::{
    blur,
    paint::{Kit, Rgba},
    text::{self, Mask},
};

pub const WIDTH: f32 = 500.0;
const MAX_H: f32 = 270.0;
const TEXT_W: f32 = WIDTH - 44.0;
const TEXTS: &str = include_str!("../../../../views/reminders-data.js");
const FONT: &[u8] = include_bytes!("../../../../fonts/KFGQPC-Hafs-V30.ttf");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Ayah,
    Dhikr,
    Dua,
}
impl Kind {
    pub fn name(self) -> &'static str {
        ["آية", "ذكر", "دعاء"][self as usize]
    }
    pub fn color(self) -> Rgba {
        [Rgba(255.0, 212.0, 121.0, 1.0), Rgba(94.0, 234.0, 212.0, 1.0), Rgba(167.0, 139.0, 250.0, 1.0)][self as usize]
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub kind: Kind,
    pub text: String,
    pub from: String,
    quran: bool,
}
impl Item {
    /// The card's label. A du'a or dhikr that is itself a verse says so: it wears a verse's brackets and
    /// number, and with only "دعاء" over it people took the label for a mistake.
    pub fn label(&self) -> &'static str {
        match (self.kind, self.quran) {
            (Kind::Dhikr, true) => "ذكر من القرآن",
            (Kind::Dua, true) => "دعاء من القرآن",
            (kind, _) => kind.name(),
        }
    }
}

/// Every text, as the page's own list has them.
pub fn items() -> Vec<Item> {
    TEXTS
        .lines()
        .filter_map(|l| {
            let word = |k: &str| {
                let l = &l[l.find(&format!("{k}: '"))? + k.len() + 3..];
                Some(l[..l.find('\'')?].to_string())
            };
            let kind = match word("kind")?.as_str() {
                "ayah" => Kind::Ayah,
                "dhikr" => Kind::Dhikr,
                _ => Kind::Dua,
            };
            Some(Item { kind, text: word("text")?, from: word("ref").unwrap_or_default(), quran: kind == Kind::Ayah || l.contains("quran: true") })
        })
        .collect()
}

/// A card laid out: its height, and its text ready to be put down.
pub struct Card {
    pub item: Item,
    /// what the copy button takes
    pub plain: String,
    pub h: f32,
    pub text_h: f32,
    /// the text's coverage by colour, from the text box's top left; the first is its soft glow
    pub marks: Vec<(Mask, Rgba)>,
}

const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
const SOFT: Rgba = Rgba(255.0, 255.0, 255.0, 0.72);

/// The words with their ornaments, and which letters (UTF-16) are brackets, verse ends and commas.
fn words(item: &Item) -> (Vec<u16>, [Vec<Range<u32>>; 3]) {
    let mut out: Vec<u16> = Vec::new();
    let mut parts: [Vec<Range<u32>>; 3] = Default::default();
    let mut put = |part: Option<usize>, s: &str| {
        let from = out.len() as u32;
        // the Qur'an font has the alef and its maddah apart (the verses are written so already)
        out.extend(s.replace('آ', "ا\u{653}").encode_utf16());
        if let Some(p) = part {
            parts[p].push(from..out.len() as u32);
        }
    };
    if item.quran {
        put(Some(0), "﴿");
    }
    for (i, w) in item.text.split(' ').enumerate() {
        if i > 0 {
            put(None, " ");
        }
        if item.quran && (1..=3).contains(&w.chars().count()) && w.chars().all(|c| ('٠'..='٩').contains(&c)) {
            put(Some(1), &format!("\u{6DD}{w}"));
            continue;
        }
        for (j, piece) in w.split('،').enumerate() {
            if j > 0 {
                put(Some(2), "،");
            }
            put(None, piece);
        }
    }
    if item.quran {
        put(Some(0), "﴾");
    }
    (out, parts)
}

/// The Qur'an font as a collection of its own, and its family's name.
pub fn collection(dw: &IDWriteFactory) -> Result<(IDWriteFontCollection, HSTRING)> {
    unsafe {
        let f: IDWriteFactory5 = dw.cast()?;
        let loader = f.CreateInMemoryFontFileLoader()?;
        f.RegisterFontFileLoader(&loader)?;
        // the font stays in the exe's own memory (its owner lives as long as the app), and the loader
        // stays registered: letters are fetched through it
        {
            let file = loader.CreateInMemoryFontFileReference(&f, FONT.as_ptr() as *const _, FONT.len() as u32, &f)?;
            let set = f.CreateFontSetBuilder()?;
            set.AddFontFile(&file)?;
            let all = f.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
            let names = all.GetFontFamily(0)?.GetFamilyNames()?;
            let mut name = vec![0u16; names.GetStringLength(0)? as usize + 1];
            names.GetString(0, &mut name)?;
            name.pop();
            Ok((all.cast()?, HSTRING::from_wide(&name)))
        }
    }
}

impl Card {
    /// `fx`: the text box's left, a fraction of a device pixel.
    pub fn new(kit: &Kit, item: Item, k: f32, fx: f32) -> Result<Card> {
        let (all, family) = kit.quran()?;
        let (t, parts) = words(&item);
        // the marks over and under the letters add no width
        let len = item.text.chars().filter(|c| !matches!(*c as u32, 0x64B..=0x65F | 0x670 | 0x6D6..=0x6ED)).count();
        let mut size: f32 = if len <= 40 { 30.0 } else if len <= 80 { 26.0 } else { 23.0 };
        unsafe {
            let mut m = DWRITE_FONT_METRICS::default();
            all.GetFontFamily(0)?.GetFont(0)?.GetMetrics(&mut m);
            let make = |size: f32| -> Result<(IDWriteTextLayout, u32, f32)> {
                let fmt = kit.dw.CreateTextFormat(&family, &all, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, windows::core::w!("ar"))?;
                fmt.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
                fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                let px = |v: u16| (v as f32 / m.designUnitsPerEm as f32 * size * k).round();
                let (up, down, line) = (px(m.ascent), px(m.descent), size * 1.6);
                let lead = ((line * k - up - down) / 2.0).floor();
                fmt.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, (lead + up) / k)?;
                let l = kit.dw.CreateTextLayout(&t, &fmt, TEXT_W, 1000.0)?;
                let l1: IDWriteTextLayout1 = l.cast()?;
                for (part, em) in [(0, 0.22), (1, 0.1), (2, 0.0)] {
                    for r in &parts[part] {
                        let r = DWRITE_TEXT_RANGE { startPosition: r.start, length: r.end - r.start };
                        if part == 2 {
                            l.SetFontCollection(None, r)?;
                            l.SetFontFamilyName(windows::core::w!("Segoe UI"), r)?;
                            l.SetFontSize(size * 0.7, r)?;
                            l1.SetCharacterSpacing(0.0, size * 0.7 * 0.15, 0.0, r)?;
                        } else {
                            l1.SetCharacterSpacing(em * size, em * size, 0.0, r)?;
                        }
                        if part == 0 {
                            // the Qur'an font has no brackets: the browser takes the next one in the list
                            l.SetFontCollection(None, r)?;
                            l.SetFontFamilyName(windows::core::w!("Sakkal Majalla"), r)?;
                        }
                        // anything here makes these letters a run of their own
                        l.SetDrawingEffect(&kit.dw, r)?;
                    }
                }
                for i in t.iter().enumerate().filter(|(_, c)| **c == 0xFDFA).map(|(i, _)| i as u32) {
                    let r = DWRITE_TEXT_RANGE { startPosition: i, length: 1 };
                    l.SetFontCollection(None, r)?;
                    l.SetFontFamilyName(windows::core::w!("Sakkal Majalla"), r)?;
                }
                Ok((l.clone(), lines(&l)?, (lead + up + down - line * k).max(0.0) / k))
            };
            // long texts step the size down until they fit
            let (l, n, over) = loop {
                let made = make(size)?;
                if size <= 17.0 || (made.1 as f32 * size * 1.6 + made.2).round() + 82.0 <= MAX_H {
                    break made;
                }
                size -= 2.0;
            };
            // text-wrap: balance: the narrowest box with as few lines
            let (mut lo, mut hi) = (0.0, TEXT_W);
            while n > 1 && hi - lo > 0.25 {
                let mid = (lo + hi) / 2.0;
                l.SetMaxWidth(mid)?;
                if lines(&l)? > n { lo = mid } else { hi = mid }
            }
            l.SetMaxWidth(hi)?;
            let text_h = n as f32 * size * 1.6;
            // half a pixel right: where the page's own text falls (measured on all six pictures)
            let x = fx + (TEXT_W - hi) / 2.0 * k + 0.5;
            let color = item.kind.color();
            let gold: Vec<_> = parts[0].iter().chain(&parts[1]).cloned().collect();
            let mut marked: Vec<_> = gold.iter().chain(&parts[2]).cloned().collect();
            marked.sort_by_key(|r| r.start);
            let mut plain = Vec::new();
            let mut at = 0;
            for r in &marked {
                plain.push(at..r.start);
                at = r.end;
            }
            plain.push(at..t.len() as u32);
            let mut marks = vec![(glow(&text::mask(&kit.dw, &l, x, 0.0, k, WHITE, &[])?, k), color.alpha(0.25))];
            for (of, c) in [(&plain, WHITE), (&gold, color), (&parts[2], SOFT)] {
                if !of.is_empty() {
                    marks.push((text::mask(&kit.dw, &l, x, 0.0, k, c, of)?, c));
                }
            }
            // copied as it is written
            let plain = String::from_utf16_lossy(&t);
            let plain = if item.quran { plain } else { plain.replace("ا\u{653}", "آ") };
            Ok(Card { h: ((text_h + over).round() + 82.0).min(MAX_H), text_h, plain, item, marks })
        }
    }
}

fn lines(l: &IDWriteTextLayout) -> Result<u32> {
    let mut m = DWRITE_TEXT_METRICS::default();
    unsafe { l.GetMetrics(&mut m)? };
    Ok(m.lineCount)
}

/// text-shadow: 0 1px 12px
fn glow(m: &Mask, k: f32) -> Mask {
    let sigma = 6.0 * k;
    let room = (sigma * 3.0).ceil() as usize;
    let (w, h) = (m.w + 2 * room, m.h + 2 * room);
    let mut a = vec![0f32; w * h];
    for (y, row) in m.a.chunks_exact(m.w.max(1)).enumerate() {
        for (x, v) in row.iter().enumerate() {
            a[(y + room) * w + x + room] = *v as f32;
        }
    }
    blur::blur::<1>(&mut a, w, h, sigma);
    Mask { x: m.x - room as i32, y: m.y - room as i32 + k.round() as i32, w, h, a: a.iter().map(|v| (v + 0.5) as u8).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_read() {
        let all = items();
        let of = |k| all.iter().filter(|i| i.kind == k).count();
        assert_eq!((of(Kind::Ayah), of(Kind::Dhikr), of(Kind::Dua)), (57, 31, 48));
        assert!(all.iter().all(|i| !i.text.is_empty()) && all[0].from == "الرعد ٢٨");
    }

    #[test]
    fn labels_say_what_a_text_is() {
        for i in items() {
            // only the Qur'an's own texts are written in its script (with its vowels)
            assert_eq!(i.quran, i.text.contains('\u{64E}'), "{}", i.text);
            let from = if i.kind == Kind::Ayah { "آية" } else { "من القرآن" };
            assert_eq!(i.quran, i.label().contains(from), "{}", i.text);
        }
        let of = |has: &str| items().into_iter().find(|i| i.text.contains(has)).unwrap().label();
        let at = |from: &str| items().into_iter().find(|i| i.from == from).unwrap().label();
        assert_eq!((at("آل عمران ١٧٣"), at("طه ١١٤"), of("اللهم أنت ربي"), of("سبحان الملك")), ("ذكر من القرآن", "دعاء من القرآن", "دعاء", "ذكر"));
    }

    #[test]
    fn ornaments_are_found() {
        let (t, p) = words(&items()[0]);
        let of = |r: &Range<u32>| String::from_utf16(&t[r.start as usize..r.end as usize]).unwrap();
        assert_eq!((of(&p[0][0]), of(&p[1][0]), of(&p[0][1]), p[2].len()), ("﴿".into(), "\u{6DD}٢٨".into(), "﴾".into(), 0));
    }
}
