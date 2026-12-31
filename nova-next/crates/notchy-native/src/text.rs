// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Text as Chrome draws it on Windows: DirectWrite's ClearType coverage averaged to grey, each letter
//! at the nearest quarter pixel, then Skia's gamma for the text's own lightness.
use std::{cell::RefCell, ffi::c_void};

use windows::{
    core::{implement, IUnknownImpl, Ref, Result, BOOL},
    Win32::{Foundation::E_NOTIMPL, Graphics::DirectWrite::*},
};

use crate::paint::{Font, Rgba};

/// Coverage; (x, y) is its place from the text's origin, device px.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}

#[derive(PartialEq, Eq, Hash)]
pub struct TextKey(String, [i32; 8], bool);
impl TextKey {
    pub fn new(s: &str, f: Font, width: f32, line: f32, at: (f32, f32), c: Rgba, k: f32) -> TextKey {
        let n = |v: f32| (v * 64.0).round() as i32;
        TextKey(s.into(), [n(f.size), f.weight, n(f.spacing), n(width), n(line), n(at.0) * 128 + n(at.1), lum(c) as i32, n(k)], f.tabular)
    }
}

/// Emoji are drawn in colour, not as a mask.
pub fn has_emoji(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x1F000..=0x1FAFF))
}

struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    a: Vec<u8>,
}

#[implement(IDWriteTextRenderer)]
struct Painter {
    dw: IDWriteFactory,
    k: f32,
    out: *const RefCell<Vec<Glyph>>, // lives on mask()'s stack, longer than this
    /// the letters wanted (UTF-16 places); none: all
    of: Vec<std::ops::Range<u32>>,
}

impl IDWritePixelSnapping_Impl for Painter_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetCurrentTransform(&self, _: *const c_void, t: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *t = DWRITE_MATRIX { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, dx: 0.0, dy: 0.0 } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> {
        Ok(self.k)
    }
}

impl IDWriteTextRenderer_Impl for Painter_Impl {
    fn DrawGlyphRun(&self, _: *const c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, desc: *const DWRITE_GLYPH_RUN_DESCRIPTION, effect: Ref<windows::core::IUnknown>) -> Result<()> {
        unsafe {
            if !self.of.is_empty() && !desc.is_null() && !self.of.iter().any(|r| r.contains(&(*desc).textPosition)) {
                return Ok(());
            }
            let run = &*run;
            let n = run.glyphCount as usize;
            let (ids, adv) = (std::slice::from_raw_parts(run.glyphIndices, n), std::slice::from_raw_parts(run.glyphAdvances, n));
            let rtl = run.bidiLevel & 1 == 1;
            let k = self.k;
            // letters with room added around them (card.rs marks them): from the right, a letter starts at
            // its own width, not at the widened one
            let own = if rtl && effect.is_some() {
                let (mut m, mut g) = (DWRITE_FONT_METRICS::default(), vec![DWRITE_GLYPH_METRICS::default(); n]);
                let face = run.fontFace.as_ref().unwrap();
                face.GetMetrics(&mut m);
                face.GetDesignGlyphMetrics(run.glyphIndices, n as u32, g.as_mut_ptr(), false)?;
                g.iter().map(|g| g.advanceWidth as f32 / m.designUnitsPerEm as f32 * run.fontEmSize).collect()
            } else {
                Vec::new()
            };
            let mut pen = x;
            for i in 0..n {
                let off = if run.glyphOffsets.is_null() { DWRITE_GLYPH_OFFSET::default() } else { *run.glyphOffsets.add(i) };
                if rtl {
                    pen -= adv[i];
                }
                let gx = pen + if rtl { own.get(i).map_or(0.0, |w| adv[i] - w) - off.advanceOffset } else { off.advanceOffset };
                if !rtl {
                    pen += adv[i];
                }
                let gx = ((gx * k + 0.125) * 4.0).floor() / 4.0;
                let gy = ((y - off.ascenderOffset) * k + 0.5).floor();
                let one = DWRITE_GLYPH_RUN { fontFace: std::mem::transmute_copy(&run.fontFace), fontEmSize: run.fontEmSize * k, glyphCount: 1, glyphIndices: &ids[i], glyphAdvances: &0.0, isSideways: run.isSideways, ..Default::default() };
                let an = self.dw.CreateGlyphRunAnalysis(&one, 1.0, None, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL, gx, gy)?;
                let b = an.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1)?;
                let (w, h) = ((b.right - b.left).max(0) as usize, (b.bottom - b.top).max(0) as usize);
                if w == 0 || h == 0 {
                    continue;
                }
                let mut rgb = vec![0u8; w * h * 3];
                an.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &b, &mut rgb)?;
                let a = rgb.chunks_exact(3).map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8).collect();
                (*self.out).borrow_mut().push(Glyph { x: b.left, y: b.top, w, a });
            }
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<windows::core::IUnknown>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn DrawStrikethrough(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<windows::core::IUnknown>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn DrawInlineObject(&self, _: *const c_void, x: f32, y: f32, o: Ref<IDWriteInlineObject>, side: BOOL, rtl: BOOL, _: Ref<windows::core::IUnknown>) -> Result<()> {
        // the "…" of a cut title
        let me: IDWriteTextRenderer = self.to_interface();
        unsafe { o.ok()?.Draw(None, &me, x, y, side.as_bool(), rtl.as_bool(), None) }
    }
}

/// A laid-out text's coverage, its origin at the device pixel fraction (fx, fy).
pub fn mask(dw: &IDWriteFactory, l: &IDWriteTextLayout, fx: f32, fy: f32, k: f32, c: Rgba, of: &[std::ops::Range<u32>]) -> Result<Mask> {
    let out = RefCell::new(Vec::new());
    let p: IDWriteTextRenderer = Painter { dw: dw.clone(), k, out: &out, of: of.to_vec() }.into();
    unsafe { l.Draw(None, &p, fx / k, fy / k)? };
    let g = out.into_inner();
    let bottom = |g: &Glyph| g.y + (g.a.len() / g.w) as i32;
    let (Some(x0), Some(y0)) = (g.iter().map(|g| g.x).min(), g.iter().map(|g| g.y).min()) else { return Ok(Mask { x: 0, y: 0, w: 0, h: 0, a: vec![] }) };
    let (w, h) = ((g.iter().map(|g| g.x + g.w as i32).max().unwrap() - x0) as usize, (g.iter().map(bottom).max().unwrap() - y0) as usize);
    let table = gamma_table(lum(c));
    let mut a = vec![0u8; w * h];
    for g in &g {
        for (i, v) in g.a.iter().enumerate() {
            let v = table[*v as usize] as u32;
            let at = &mut a[((g.y - y0) as usize + i / g.w) * w + (g.x - x0) as usize + i % g.w];
            // letters that touch are painted one over the other
            *at = (v + *at as u32 * (255 - v) / 255) as u8;
        }
    }
    Ok(Mask { x: x0, y: y0, w, h, a })
}

// what Chrome takes from Windows' text settings here, found by comparing with the page
const GAMMA: f32 = 2.2;
const CONTRAST: f32 = 1.0;

/// The text colour's lightness in Skia's eight steps.
fn lum(c: Rgba) -> u8 {
    let g = GAMMA;
    let l = |v: f32| (v / 255.0).powf(g);
    let y = ((l(c.0) * 0.2126 + l(c.1) * 0.7152 + l(c.2) * 0.0722).powf(1.0 / g) * 255.0).round() as u8;
    let v = y >> 5;
    v << 5 | v << 2 | v >> 1
}

/// SkMaskGamma: coverage corrected so that light and dark text look equally heavy.
fn gamma_table(lum: u8) -> [u8; 256] {
    let g = GAMMA;
    let src = lum as f32 / 255.0;
    let dst = 1.0 - src;
    let (lin_src, lin_dst) = (src.powf(g), dst.powf(g));
    let contrast = CONTRAST * lin_dst;
    std::array::from_fn(|i| {
        let raw = i as f32 / 255.0;
        let a = raw + (1.0 - raw) * contrast * raw;
        let out = if (dst - src).abs() < 1.0 / 256.0 { a } else { ((lin_src * a + (1.0 - a) * lin_dst).powf(1.0 / g) - dst) / (src - dst) };
        (out * 255.0).round() as u8
    })
}