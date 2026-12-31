// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Direct2D drawing on the CPU (a software target on a DIB, so no graphics card memory and no GPU
//! work while a game runs), in CSS pixels, with the browser's rules: boxes snap to whole device
//! pixels, text sits on a whole device row, shadows are blurred by half their CSS radius.
use std::{cell::{Cell, RefCell}, collections::HashMap, ffi::c_void, rc::Rc};

use windows::{
    core::{w, Interface, Result, BOOL, PCWSTR},
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::{DXGI_FORMAT_A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM},
            Gdi::*,
            Imaging::*,
        },
        System::Com::*,
    },
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::{
    blur, theme,
    text::{self, Mask, TextKey},
};

/// r, g, b (0..255), a (0..1)
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rgba(pub f32, pub f32, pub f32, pub f32);

impl Rgba {
    pub fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.0 / 255.0, g: self.1 / 255.0, b: self.2 / 255.0, a: self.3 }
    }
    pub fn alpha(self, k: f32) -> Rgba {
        Rgba(self.0, self.1, self.2, self.3 * k)
    }
    /// CSS colour interpolation (premultiplied)
    pub fn mix(self, to: Rgba, t: f32) -> Rgba {
        let a = self.3 + (to.3 - self.3) * t;
        if a <= 0.0 {
            return Rgba(0.0, 0.0, 0.0, 0.0);
        }
        let m = |x: f32, y: f32| (x * self.3 + (y * to.3 - x * self.3) * t) / a;
        Rgba(m(self.0, to.0), m(self.1, to.1), m(self.2, to.2), a)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn inset(self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    /// The box around both.
    pub fn with(self, b: Rect) -> Rect {
        let (x, y) = (self.x.min(b.x), self.y.min(b.y));
        Rect::new(x, y, (self.x + self.w).max(b.x + b.w) - x, (self.y + self.h).max(b.y + b.h) - y)
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    fn d2d(self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
    fn rounded(self, r: f32) -> D2D1_ROUNDED_RECT {
        let r = r.min(self.w / 2.0).min(self.h / 2.0).max(0.0);
        D2D1_ROUNDED_RECT { rect: self.d2d(), radiusX: r, radiusY: r }
    }
}

/// CSS box-shadow: offset y, blur radius, spread, colour (x is always 0 here)
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub size: f32,
    pub weight: i32,
    pub spacing: f32,
    pub tabular: bool,
    /// Consolas (a colour's code)
    pub mono: bool,
}

pub const fn font(size: f32, weight: i32) -> Font {
    Font { size, weight, spacing: 0.0, tabular: false, mono: false }
}

/// A picture on the CPU: premultiplied BGRA.
#[derive(Clone, Default)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// The factories, shared by every surface, and the text at `k` device pixels per CSS pixel.
pub struct Kit {
    k: Cell<f32>,
    pub d2d: ID2D1Factory,
    pub dw: IDWriteFactory,
    wic: IWICImagingFactory,
    round: ID2D1StrokeStyle,
    pub masks: RefCell<HashMap<TextKey, Rc<Mask>>>,
    shadows: RefCell<HashMap<[u32; 13], Rc<Mask>>>,
    formats: RefCell<HashMap<(u32, i32, bool, u32), (IDWriteTextFormat, f32, f32)>>,
    icons: RefCell<HashMap<(usize, usize), ID2D1PathGeometry>>,
    tabular: IDWriteTypography,
    /// a theme writes everything in Consolas
    mono: bool,
    /// the first of FAMILIES this computer has
    family: PCWSTR,
    quran: std::cell::OnceCell<(IDWriteFontCollection, windows::core::HSTRING)>,
}

/// What everything is written in: Bahnschrift comes with Windows 10 and 11, the others stand in for it.
const FAMILIES: [PCWSTR; 4] = [w!("Bahnschrift"), w!("Segoe UI Variable Display"), w!("Segoe UI Variable Text"), w!("Segoe UI")];

/// One of the computer's font families; None when it isn't there.
fn installed(dw: &IDWriteFactory, name: PCWSTR) -> Option<IDWriteFontFamily> {
    unsafe {
        let mut fonts = None;
        dw.GetSystemFontCollection(&mut fonts, false).ok()?;
        let fonts = fonts?;
        let (mut i, mut found) = (0, BOOL(0));
        fonts.FindFamilyName(name, &mut i, &mut found).ok()?;
        if !found.as_bool() {
            return None;
        }
        fonts.GetFontFamily(i).ok()
    }
}

impl Kit {
    /// COM must be ready on this thread.
    pub fn new(k: f32) -> Result<Kit> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let round = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            let tabular = dw.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            let family = FAMILIES.into_iter().skip(theme::classic() as usize).find(|f| installed(&dw, *f).is_some()).unwrap_or(FAMILIES[FAMILIES.len() - 1]);
            Ok(Kit { k: Cell::new(k), d2d, dw, wic, round, masks: Default::default(), shadows: Default::default(), formats: Default::default(), icons: Default::default(), tabular, mono: theme::now().is_some_and(|t| t.mono), family, quran: Default::default() })
        }
    }

    /// Text is laid out for this scale from now on: the pieces of the open island each have their own.
    pub fn at(&self, k: f32) {
        self.k.set(k);
    }

    /// The format of a size and weight, and the browser's ascent and descent for it (whole device px).
    fn format(&self, f: Font) -> Result<(IDWriteTextFormat, f32, f32)> {
        let key = (f.size.to_bits(), f.weight, f.mono, self.k.get().to_bits());
        let family = if f.mono || self.mono { w!("Consolas") } else { self.family };
        if let Some(x) = self.formats.borrow().get(&key) {
            return Ok(x.clone());
        }
        let made = unsafe {
            let fmt = self.dw.CreateTextFormat(family, None, DWRITE_FONT_WEIGHT(f.weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, f.size, w!("en-us"))?;
            // everything was laid out in Segoe UI's line (1.33): Bahnschrift, and a font that isn't there, keep
            // its height, with the capitals and figures in its middle, level with the icons beside them
            let mut m = DWRITE_FONT_METRICS { designUnitsPerEm: 2048, ascent: 2080, descent: 644, ..Default::default() };
            if let Some(face) = installed(&self.dw, family).filter(|_| family != FAMILIES[0]).and_then(|x| x.GetFirstMatchingFont(DWRITE_FONT_WEIGHT(f.weight), DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()) {
                face.GetMetrics(&mut m);
            }
            let px = |v: u16| (v as f32 / m.designUnitsPerEm as f32 * f.size * self.k.get()).round();
            (fmt, px(m.ascent), px(m.descent))
        };
        self.formats.borrow_mut().insert(key, made.clone());
        Ok(made)
    }

    /// The Qur'an font, made ready with the first card.
    pub fn quran(&self) -> Result<(IDWriteFontCollection, windows::core::HSTRING)> {
        if self.quran.get().is_none() {
            let _ = self.quran.set(crate::card::collection(&self.dw)?);
        }
        Ok(self.quran.get().unwrap().clone())
    }

    /// Once nothing moves: the shadows of shapes on the way are given back.
    pub fn trim(&self) {
        self.shadows.borrow_mut().clear();
    }

    /// The height of a line of text with line-height: normal, CSS px.
    pub fn line(&self, f: Font) -> f32 {
        self.format(f).map_or(0.0, |(_, a, d)| (a + d) / self.k.get())
    }

    pub fn layout(&self, s: &str, f: Font, width: f32, wrap: bool) -> Result<IDWriteTextLayout> {
        let (fmt, ..) = self.format(f)?;
        // DirectWrite's own "…" swallows the space before it, the browser's doesn't: cut here instead
        if !wrap && !rtl(s) && width < 1000.0 && !s.ends_with('…') && self.measure(s, f) > width {
            let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
            let n = ends.partition_point(|&i| self.measure(&format!("{}…", &s[..i]), f) <= width);
            return self.layout(&format!("{}…", &s[..ends[n.max(1) - 1]]), f, width, false);
        }
        let t: Vec<u16> = s.encode_utf16().collect();
        let all = DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 };
        unsafe {
            let l = self.dw.CreateTextLayout(&t, &fmt, width.max(0.0), 1000.0)?;
            if f.tabular {
                l.SetTypography(&self.tabular, all)?;
            }
            if f.spacing != 0.0 {
                l.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, f.spacing, 0.0, all)?;
            }
            if !wrap {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let dots = self.dw.CreateEllipsisTrimmingSign(&fmt)?;
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            }
            // dir="auto": an Arabic title reads from the right
            if rtl(s) {
                l.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
            }
            Ok(l)
        }
    }

    /// How many lines a text takes when it may wrap at `width`.
    pub fn lines(&self, s: &str, f: Font, width: f32) -> u32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        self.layout(s, f, width, true).map_or(0, |l| if unsafe { l.GetMetrics(&mut m) }.is_ok() { m.lineCount } else { 0 })
    }

    /// As much of a text as `most` lines hold, with "…" where it was cut.
    pub fn cut(&self, s: &str, f: Font, width: f32, most: u32) -> String {
        if self.lines(s, f, width) <= most {
            return s.into();
        }
        let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
        let n = ends.partition_point(|&i| self.lines(&format!("{}…", &s[..i]), f, width) <= most);
        format!("{}…", s[..ends[n.max(1) - 1]].trim_end())
    }

    /// The width a line of text takes, in the browser's steps of 1/64 device px.
    pub fn measure(&self, s: &str, f: Font) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        match self.layout(s, f, 10_000.0, false) {
            Ok(l) if unsafe { l.GetMetrics(&mut m) }.is_ok() => (m.widthIncludingTrailingWhitespace * self.k.get() * 64.0).ceil() / 64.0 / self.k.get(),
            _ => 0.0,
        }
    }

    /// An SVG path (a 24 x 24 icon's), made once. `d` is a constant: its address is its name.
    fn icon(&self, d: &'static str) -> Result<ID2D1PathGeometry> {
        let key = (d.as_ptr() as usize, d.len());
        if let Some(g) = self.icons.borrow().get(&key) {
            return Ok(g.clone());
        }
        let g = svg_path(&self.d2d, d)?;
        self.icons.borrow_mut().insert(key, g.clone());
        Ok(g)
    }

    /// A PNG / JPEG in memory, cut to a square from its middle (object-fit: cover) at `side` pixels.
    pub fn decode_square(&self, bytes: &[u8], side: u32) -> Result<Pixels> {
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let dec = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let frame = dec.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let s = w.min(h);
            let clip = self.wic.CreateBitmapClipper()?;
            clip.Initialize(&frame, &WICRect { X: ((w - s) / 2) as i32, Y: ((h - s) / 2) as i32, Width: s as i32, Height: s as i32 })?;
            let conv = self.wic.CreateFormatConverter()?;
            conv.Initialize(&clip, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let scale = self.wic.CreateBitmapScaler()?;
            scale.Initialize(&conv, side, side, if side < s { WICBitmapInterpolationModeFant } else { WICBitmapInterpolationModeLinear })?;
            let mut px = vec![0u8; (side * side * 4) as usize];
            scale.CopyPixels(std::ptr::null(), side * 4, &mut px)?;
            Ok(Pixels { w: side as usize, h: side as usize, px })
        }
    }

    /// A PNG file's pixels, premultiplied (the comparison's reference pictures).
    pub fn read_png(&self, path: &str) -> Result<Pixels> {
        let bytes = std::fs::read(path)?;
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(&bytes)?;
            let frame = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let conv = self.wic.CreateFormatConverter()?;
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut px = vec![0u8; (w * h * 4) as usize];
            conv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok(Pixels { w: w as usize, h: h as usize, px })
        }
    }

    pub fn write_png(&self, path: &str, p: &Pixels) -> Result<()> {
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromFilename(&windows::core::HSTRING::from(path), 0x4000_0000)?;
            let enc = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.unwrap();
            frame.Initialize(None)?;
            let bmp = self.wic.CreateBitmapFromMemory(p.w as u32, p.h as u32, &GUID_WICPixelFormat32bppPBGRA, p.w as u32 * 4, &p.px)?;
            frame.WriteSource(&bmp, std::ptr::null())?;
            frame.Commit()?;
            enc.Commit()
        }
    }
}

/// dir="auto": the first letter with a direction decides.
pub fn rtl(s: &str) -> bool {
    s.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c as u32, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

/// SVG path data to a geometry: M L H V C S A Z, upper and lower case (all the icons use).
fn svg_path(d2d: &ID2D1Factory, d: &str) -> Result<ID2D1PathGeometry> {
    struct P<'a>(&'a [u8], usize);
    impl P<'_> {
        fn skip(&mut self) {
            while self.0.get(self.1).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
                self.1 += 1;
            }
        }
        fn number_next(&mut self) -> bool {
            self.skip();
            self.0.get(self.1).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'.' | b'+'))
        }
        fn num(&mut self) -> f32 {
            self.skip();
            let s = self.1;
            let mut dot = false;
            while let Some(&c) = self.0.get(self.1) {
                match c {
                    b'0'..=b'9' => {}
                    b'-' | b'+' if self.1 == s => {}
                    b'.' if !dot => dot = true,
                    _ => break,
                }
                self.1 += 1;
            }
            std::str::from_utf8(&self.0[s..self.1]).unwrap().parse().expect("svg number")
        }
        fn flag(&mut self) -> bool {
            self.skip();
            self.1 += 1;
            self.0[self.1 - 1] == b'1'
        }
    }
    let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
    unsafe {
        let g = d2d.CreatePathGeometry()?;
        let s = g.Open()?;
        s.SetFillMode(D2D1_FILL_MODE_WINDING);
        let mut p = P(d.as_bytes(), 0);
        let (mut x, mut y, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32);
        let (mut cx, mut cy) = (0f32, 0f32); // the last curve's second control point
        let mut open = false;
        let mut cmd = b'M';
        loop {
            p.skip();
            let Some(&c) = p.0.get(p.1) else { break };
            if c.is_ascii_alphabetic() {
                cmd = c;
                p.1 += 1;
            }
            let rel = cmd.is_ascii_lowercase();
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            let op = cmd.to_ascii_uppercase();
            if op == b'Z' {
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
                open = false;
                (x, y) = (sx, sy);
                continue;
            }
            if op == b'M' {
                if open {
                    s.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                (x, y) = (ox + p.num(), oy + p.num());
                (sx, sy) = (x, y);
                s.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                open = true;
                cmd = if rel { b'l' } else { b'L' };
                continue;
            }
            if !open {
                s.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                (sx, sy) = (x, y);
                open = true;
            }
            debug_assert!(p.number_next());
            match op {
                b'L' => (x, y) = (ox + p.num(), oy + p.num()),
                b'H' => x = ox + p.num(),
                b'V' => y = oy + p.num(),
                b'C' | b'S' => {
                    let (x1, y1) = if op == b'C' { (ox + p.num(), oy + p.num()) } else { (2.0 * x - cx, 2.0 * y - cy) };
                    (cx, cy) = (ox + p.num(), oy + p.num());
                    (x, y) = (ox + p.num(), oy + p.num());
                    s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(cx, cy), point3: v(x, y) });
                    continue;
                }
                b'A' => {
                    let (rx, ry, rot) = (p.num(), p.num(), p.num());
                    let (large, sweep) = (p.flag(), p.flag());
                    (x, y) = (ox + p.num(), oy + p.num());
                    s.AddArc(&D2D1_ARC_SEGMENT {
                        point: v(x, y),
                        size: D2D_SIZE_F { width: rx, height: ry },
                        rotationAngle: rot,
                        sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    });
                    (cx, cy) = (x, y);
                    continue;
                }
                _ => panic!("svg command {}", cmd as char),
            }
            (cx, cy) = (x, y);
            s.AddLine(v(x, y));
        }
        if open {
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        s.Close()?;
        Ok(g)
    }
}

/// A picture to draw on: a DIB (what UpdateLayeredWindow takes) with a Direct2D target over it.
pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
    pub k: f32,
    pub rt: ID2D1DCRenderTarget,
    /// where (0, 0) of what is drawn falls, in device pixels
    pub at: Cell<(i32, i32)>,
    /// how big all of it is drawn, and about which point: for a moment only, words are made for `k`
    pub zoom: Cell<(f32, (f32, f32))>,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

impl Surface {
    /// `w` x `h` device pixels at `k` device pixels per CSS pixel.
    pub fn new(kit: &Kit, w: i32, h: i32, k: f32) -> Result<Surface> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(dc, bmp.into());
            let props = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, ..Default::default() };
            let rt = kit.d2d.CreateDCRenderTarget(&props)?;
            rt.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
            rt.SetDpi(96.0 * k, 96.0 * k);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Surface { dc, bmp, old, bits: bits as *mut u8, w, h, k, rt, at: Default::default(), zoom: Cell::new((1.0, (0.0, 0.0))) })
        }
    }

    /// What is drawn from now on is drawn at this scale.
    pub fn set_k(&mut self, k: f32) {
        self.k = k;
        unsafe { self.rt.SetDpi(96.0 * k, 96.0 * k) }
    }

    pub fn begin(&self) {
        unsafe {
            self.rt.BeginDraw();
            self.transform(&Matrix3x2::identity());
            self.rt.Clear(Some(&D2D1_COLOR_F::default()));
        }
    }
    /// Draws in this box only, on what is there; pop_box() ends it.
    pub fn begin_over(&self, r: Rect) {
        unsafe {
            self.rt.BeginDraw();
            self.transform(&Matrix3x2::identity());
            self.rt.PushAxisAlignedClip(&self.snap_rect(r).d2d(), D2D1_ANTIALIAS_MODE_ALIASED);
        }
    }
    /// The same, with nothing left in it.
    pub fn begin_in(&self, r: Rect) {
        self.begin_over(r);
        unsafe { self.rt.Clear(None) }
    }
    pub fn end(&self) -> Result<()> {
        unsafe {
            self.rt.EndDraw(None, None)?;
            let _ = GdiFlush();
        }
        Ok(())
    }

    #[allow(clippy::mut_from_ref)]
    pub fn pixels_mut(&self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }
    /// The pixels (premultiplied BGRA), after end().
    pub fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }

    /// A small rounded box painted without Direct2D, 4 x 4 samples a pixel (between end() and begin()).
    pub fn pill(&self, r: Rect, (rx, ry): (f32, f32), c: Rgba) {
        let (k, at, c) = (self.k, self.at.get(), theme::paint(c));
        let r = Rect { x: r.x + at.0 as f32 / k, y: r.y + at.1 as f32 / k, ..r };
        let (x0, y0) = ((r.x * k) as i32, (r.y * k) as i32);
        let (x1, y1) = ((((r.x + r.w) * k).ceil() as i32).min(self.w), (((r.y + r.h) * k).ceil() as i32).min(self.h));
        let (mx, my) = r.center();
        let inside = |x: f32, y: f32| {
            let (dx, dy) = ((x - mx).abs() - r.w / 2.0, (y - my).abs() - r.h / 2.0);
            let (cx, cy) = (((dx + rx) / rx).max(0.0), ((dy + ry) / ry).max(0.0));
            dx <= 0.0 && dy <= 0.0 && cx * cx + cy * cy <= 1.0
        };
        let px = self.pixels_mut();
        for y in y0.max(0)..y1 {
            for x in x0.max(0)..x1 {
                let n = (0..16).filter(|i| inside((x as f32 + (i % 4) as f32 / 4.0 + 0.125) / k, (y as f32 + (i / 4) as f32 / 4.0 + 0.125) / k)).count();
                let a = n as f32 / 16.0 * c.3;
                let p = &mut px[((y * self.w + x) * 4) as usize..][..4];
                for (p, v) in p.iter_mut().zip([c.2, c.1, c.0, 255.0]) {
                    *p = (v * a + *p as f32 * (1.0 - a)).round() as u8;
                }
            }
        }
    }

    /// A CSS px value on a whole device pixel.
    pub fn snap(&self, v: f32) -> f32 {
        (v * self.k + 0.001).round() / self.k
    }
    /// A box as the browser paints it: each edge on a whole device pixel.
    pub fn snap_rect(&self, r: Rect) -> Rect {
        let (x, y) = (self.snap(r.x), self.snap(r.y));
        Rect::new(x, y, self.snap(r.x + r.w) - x, self.snap(r.y + r.h) - y)
    }

    pub fn transform(&self, m: &Matrix3x2) {
        let ((x, y), (z, (cx, cy))) = (self.at.get(), self.zoom.get());
        let m = *m * Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: cx - cx * z, M32: cy - cy * z };
        unsafe { self.rt.SetTransform(&Matrix3x2 { M31: m.M31 + x as f32 / self.k, M32: m.M32 + y as f32 / self.k, ..m }) }
    }

    fn brush(&self, c: Rgba) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.rt.CreateSolidColorBrush(&theme::paint(c).d2d(), None) }
    }

    pub fn fill(&self, r: Rect, radius: f32, c: Rgba) -> Result<()> {
        if r.w <= 0.0 || r.h <= 0.0 || c.3 <= 0.0 {
            return Ok(());
        }
        unsafe {
            let b = self.brush(c)?;
            if radius > 0.0 { self.rt.FillRoundedRectangle(&r.rounded(radius), &b) } else { self.rt.FillRectangle(&r.d2d(), &b) }
        }
        Ok(())
    }

    /// The ring between two rounded boxes (box-shadow without blur: outside or inset).
    pub fn ring(&self, kit: &Kit, outer: Rect, ro: f32, inner: Rect, ri: f32, c: Rgba) -> Result<()> {
        unsafe {
            let a = kit.d2d.CreateRoundedRectangleGeometry(&outer.rounded(ro))?;
            let b = kit.d2d.CreateRoundedRectangleGeometry(&inner.rounded(ri))?;
            let g = kit.d2d.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(a.cast()?), Some(b.cast()?)])?;
            self.rt.FillGeometry(&g, &self.brush(c)?, None);
        }
        Ok(())
    }

    /// The inner edge of a rounded box, `width` thick, painted with `b`.
    fn rim(&self, kit: &Kit, r: Rect, radius: f32, width: f32, b: &ID2D1Brush) -> Result<()> {
        unsafe {
            let a = kit.d2d.CreateRoundedRectangleGeometry(&r.rounded(radius))?;
            let i = kit.d2d.CreateRoundedRectangleGeometry(&r.inset(width).rounded((radius - width).max(0.0)))?;
            let g = kit.d2d.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(a.cast()?), Some(i.cast()?)])?;
            self.rt.FillGeometry(&g, b, None);
        }
        Ok(())
    }
    /// The edge lit from `from` to `to`.
    #[allow(clippy::too_many_arguments)]
    pub fn rim_line(&self, kit: &Kit, r: Rect, radius: f32, width: f32, from: (f32, f32), to: (f32, f32), stops: &[(f32, Rgba)]) -> Result<()> {
        let b = unsafe { self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: from.0, Y: from.1 }, endPoint: Vector2 { X: to.0, Y: to.1 } }, None, &self.stops(stops)?)? };
        self.rim(kit, r, radius, width, &b.cast()?)
    }
    /// The edge as thick glass bends it: the picture that lies over `at`, larger by `by` about the box's middle.
    #[allow(clippy::too_many_arguments)]
    pub fn rim_bent(&self, kit: &Kit, b: &ID2D1Bitmap, at: Rect, r: Rect, radius: f32, width: f32, by: f32) -> Result<()> {
        let (cx, cy) = r.center();
        let brush = unsafe {
            let s = b.GetSize();
            let m = Matrix3x2 { M11: at.w / s.width * by, M12: 0.0, M21: 0.0, M22: at.h / s.height * by, M31: cx + (at.x - cx) * by, M32: cy + (at.y - cy) * by };
            self.rt.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: m }))?
        };
        self.rim(kit, r, radius, width, &brush.cast()?)
    }

    /// linear-gradient(<angle>, stops) over the box `r`, painted in the rounded box `fill`.
    pub fn linear(&self, fill: Rect, radius: f32, r: Rect, deg: f32, stops: &[(f32, Rgba)]) -> Result<()> {
        let (sin, cos) = deg.to_radians().sin_cos();
        let len = (r.w * sin).abs() + (r.h * cos).abs();
        let (cx, cy) = r.center();
        let (dx, dy) = (sin * len / 2.0, -cos * len / 2.0);
        unsafe {
            let b = self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: cx - dx, Y: cy - dy }, endPoint: Vector2 { X: cx + dx, Y: cy + dy } }, None, &self.stops(stops)?)?;
            self.rt.FillRoundedRectangle(&fill.rounded(radius), &b);
        }
        Ok(())
    }

    /// radial-gradient(<rx> <ry> at <cx> <cy>, stops) painted in the rounded box `fill`.
    #[allow(clippy::too_many_arguments)]
    pub fn radial(&self, fill: Rect, radius: f32, c: (f32, f32), radii: (f32, f32), stops: &[(f32, Rgba)], opacity: f32) -> Result<()> {
        unsafe {
            let b = self.rt.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: c.0, Y: c.1 }, gradientOriginOffset: Vector2::default(), radiusX: radii.0, radiusY: radii.1 }, None, &self.stops(stops)?)?;
            b.SetOpacity(opacity);
            self.rt.FillRoundedRectangle(&fill.rounded(radius), &b);
        }
        Ok(())
    }

    fn stops(&self, stops: &[(f32, Rgba)]) -> Result<ID2D1GradientStopCollection> {
        let s: Vec<_> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: theme::paint(*c).d2d() }).collect();
        unsafe { self.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }

    /// Text whose line box starts at `y` and is `line` CSS px high (0: line-height normal), cut with an
    /// ellipsis at `width`, or going on below when it may `wrap`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, kit: &Kit, s: &str, f: Font, x: f32, y: f32, line: f32, width: f32, wrap: bool, c: Rgba) -> Result<()> {
        if s.is_empty() || c.3 <= 0.0 {
            return Ok(());
        }
        let (_, up, down) = kit.format(f)?;
        let l = kit.layout(s, f, width, wrap)?;
        let lead = if line > 0.0 { ((line * self.k - up - down) / 2.0).floor() } else { 0.0 };
        // the baseline on a whole device row
        let base = (y * self.k + lead + up).round() / self.k;
        unsafe {
            l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, if line > 0.0 { line } else { (up + down) / self.k }, up / self.k)?;
            let (box_y, y) = (y, base - up / self.k);
            if text::has_emoji(s) {
                self.rt.DrawTextLayout(Vector2 { X: x, Y: y }, &l, &self.brush(c)?, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                return Ok(());
            }
            // the same words in the same place are drawn once and kept: moving frames only copy them
            let (px, py) = (x * self.k, y * self.k);
            let key = TextKey::new(s, f, width, line, (px.fract(), py.fract()), c, self.k);
            let kept = kit.masks.borrow().get(&key).cloned();
            let m = match kept {
                Some(m) => m,
                None => {
                    let m = Rc::new(text::mask(&kit.dw, &l, px.fract(), py.fract(), self.k, c, &[])?);
                    let mut all = kit.masks.borrow_mut();
                    if all.len() >= 64 {
                        all.clear();
                    }
                    all.insert(key, m.clone());
                    m
                }
            };
            // a cut line is cut at its box's top and bottom too: the tail of a "g" can lose a row
            let cut = !wrap && line > 0.0;
            if cut {
                self.rt.PushAxisAlignedClip(&Rect { x: 0.0, w: self.w as f32, ..self.snap_rect(Rect::new(x, box_y, 1.0, line)) }.d2d(), D2D1_ANTIALIAS_MODE_ALIASED);
            }
            let done = self.stamp(&m.a, m.w, m.h, (px.trunc() + m.x as f32, py.trunc() + m.y as f32), c);
            if cut {
                self.rt.PopAxisAlignedClip();
            }
            done
        }
    }

    /// An icon's paths (viewBox 24) in a box: stroked `Some(width)` (viewBox units) or filled. It is
    /// a whole number of device pixels, as near the middle of its box as they allow.
    pub fn icon(&self, kit: &Kit, paths: &[&'static str], r: Rect, stroke: Option<f32>, c: Rgba) -> Result<()> {
        unsafe {
            let ((mx, my), w, h) = (r.center(), self.snap(r.w), self.snap(r.h));
            let r = Rect::new(self.snap(mx - w / 2.0), self.snap(my - h / 2.0), w, h);
            // nothing of it shows outside its own box, but for the soft edge of a line on it
            self.rt.PushAxisAlignedClip(&r.inset(-1.0 / self.k).d2d(), D2D1_ANTIALIAS_MODE_ALIASED);
            let mut was = Matrix3x2::identity();
            self.rt.GetTransform(&mut was);
            self.rt.SetTransform(&(Matrix3x2 { M11: r.w / 24.0, M12: 0.0, M21: 0.0, M22: r.h / 24.0, M31: r.x, M32: r.y } * was));
            let b = self.brush(c)?;
            for d in paths {
                let g = kit.icon(d)?;
                match stroke {
                    Some(w) => self.rt.DrawGeometry(&g, &b, w, &kit.round),
                    None => self.rt.FillGeometry(&g, &b, None),
                }
            }
            self.rt.SetTransform(&was);
            self.rt.PopAxisAlignedClip();
        }
        Ok(())
    }

    /// Scales what follows about a point, on top of the transform already there, which is given back.
    pub fn scale_about(&self, x: f32, y: f32, k: f32) -> Matrix3x2 {
        let mut was = Matrix3x2::identity();
        unsafe {
            self.rt.GetTransform(&mut was);
            self.rt.SetTransform(&(Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x - x * k, M32: y - y * k } * was));
        }
        was
    }

    /// Turns what follows about a point by `a` radians, as scale_about does.
    pub fn turn_about(&self, x: f32, y: f32, a: f32) -> Matrix3x2 {
        let mut was = Matrix3x2::identity();
        let (sin, cos) = a.sin_cos();
        unsafe {
            self.rt.GetTransform(&mut was);
            self.rt.SetTransform(&(Matrix3x2 { M11: cos, M12: sin, M21: -sin, M22: cos, M31: x - x * cos + y * sin, M32: y - x * sin - y * cos } * was));
        }
        was
    }
    /// What scale_about and turn_about gave back.
    pub fn back(&self, was: &Matrix3x2) {
        unsafe { self.rt.SetTransform(was) }
    }

    /// A part of a circle's line, clockwise from its top, with round ends.
    pub fn arc(&self, kit: &Kit, (cx, cy): (f32, f32), r: f32, width: f32, part: f32, c: Rgba) -> Result<()> {
        unsafe {
            let b = self.brush(c)?;
            if part >= 0.9999 {
                self.rt.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &b, width, None);
                return Ok(());
            }
            let (sin, cos) = (part.max(1e-4) * std::f32::consts::TAU).sin_cos();
            let g = kit.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(Vector2 { X: cx, Y: cy - r }, D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT { point: Vector2 { X: cx + r * sin, Y: cy - r * cos }, size: D2D_SIZE_F { width: r, height: r }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: if part > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            self.rt.DrawGeometry(&g, &b, width, &kit.round);
        }
        Ok(())
    }

    pub fn bitmap(&self, p: &Pixels) -> Result<ID2D1Bitmap> {
        self.bitmap_of(&p.px, p.w, p.h)
    }
    pub fn bitmap_of(&self, px: &[u8], w: usize, h: usize) -> Result<ID2D1Bitmap> {
        assert!(px.len() >= w * h * 4);
        let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(px.as_ptr() as *const c_void), w as u32 * 4, &props) }
    }

    pub fn image(&self, b: &ID2D1Bitmap, r: Rect, opacity: f32) {
        unsafe { self.rt.DrawBitmap(b, Some(&r.d2d()), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
    }

    /// A picture filling a box with rounded corners.
    pub fn image_rounded(&self, b: &ID2D1Bitmap, r: Rect, radius: f32) -> Result<()> {
        self.image_in(b, r, r, radius)
    }
    /// A picture over the box `r`, painted in the rounded box `fill`.
    pub fn image_in(&self, b: &ID2D1Bitmap, r: Rect, fill: Rect, radius: f32) -> Result<()> {
        unsafe {
            let s = b.GetSize();
            let m = Matrix3x2 { M11: r.w / s.width, M12: 0.0, M21: 0.0, M22: r.h / s.height, M31: r.x, M32: r.y };
            let brush = self.rt.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: m }))?;
            self.rt.FillRoundedRectangle(&fill.rounded(radius), &brush);
        }
        Ok(())
    }

    /// Everything until pop() is cut to a rounded box.
    pub fn push_clip(&self, kit: &Kit, r: Rect, radius: f32) -> Result<()> {
        unsafe {
            let g: ID2D1Geometry = kit.d2d.CreateRoundedRectangleGeometry(&r.rounded(radius))?.cast()?;
            let p = D2D1_LAYER_PARAMETERS {
                contentBounds: r.d2d(),
                geometricMask: std::mem::ManuallyDrop::new(Some(g)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.rt.PushLayer(&p, None);
            drop(std::mem::ManuallyDrop::into_inner(p.geometricMask));
        }
        Ok(())
    }
    /// Everything until pop_box() is cut to a plain box.
    pub fn push_box(&self, r: Rect) {
        unsafe { self.rt.PushAxisAlignedClip(&self.snap_rect(r).d2d(), D2D1_ANTIALIAS_MODE_ALIASED) }
    }
    pub fn pop_box(&self) {
        unsafe { self.rt.PopAxisAlignedClip() }
    }
    /// Everything until pop() is drawn together, then faded.
    pub fn push_opacity(&self, r: Rect, opacity: f32) {
        let p = D2D1_LAYER_PARAMETERS { contentBounds: r.d2d(), maskTransform: Matrix3x2::identity(), opacity: opacity.clamp(0.0, 1.0), ..Default::default() };
        unsafe { self.rt.PushLayer(&p, None) }
    }
    pub fn pop(&self) {
        unsafe { self.rt.PopLayer() }
    }

    /// Colour through a coverage picture whose top left is at a whole device pixel.
    pub fn stamp(&self, a: &[u8], w: usize, h: usize, at: (f32, f32), c: Rgba) -> Result<()> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            let bmp = self.rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(a.as_ptr() as *const c_void), w as u32, &props)?;
            self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            let dest = Rect::new(at.0 / self.k, at.1 / self.k, w as f32 / self.k, h as f32 / self.k).d2d();
            self.rt.FillOpacityMask(&bmp, &self.brush(c)?, D2D1_OPACITY_MASK_CONTENT_GRAPHICS, Some(&dest), None);
            self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        Ok(())
    }

    /// Light all around a rounded box that covers its middle, as far as a blur of `soft`: made from how
    /// far each pixel is, with nothing to blur, so it costs little while the box grows.
    pub fn halo(&self, r: Rect, radius: f32, soft: f32, c: Rgba) -> Result<()> {
        if c.3 <= 0.0 {
            return Ok(());
        }
        const STEPS: usize = 256;
        let (k, far) = (self.k, soft * 2.6);
        // half at the edge, nothing at `far` outside
        let light: [u8; STEPS + 1] = std::array::from_fn(|i| {
            // as a blur's edge falls off
            let v = i as f32 / STEPS as f32 * 2.6;
            (127.5 * (-v * (0.717 + 0.416 * v)).exp()) as u8
        });
        let (x0, y0) = (((r.x - far) * k).floor().max(-(self.at.get().0 as f32)), ((r.y - far) * k).floor().max(-(self.at.get().1 as f32)));
        let (w, h) = ((((r.x + r.w + far) * k).ceil() - x0).max(0.0) as usize, (((r.y + r.h + far) * k).ceil() - y0).max(0.0) as usize);
        let ((mx, my), by) = (r.center(), STEPS as f32 / far);
        let mut a = vec![0u8; w * h];
        let across: Vec<f32> = (0..w).map(|x| ((x as f32 + x0 + 0.5) / k - mx).abs() - r.w / 2.0 + radius).collect();
        for (y, row) in a.chunks_exact_mut(w.max(1)).enumerate() {
            let dy = ((y as f32 + y0 + 0.5) / k - my).abs() - r.h / 2.0 + radius;
            let dy2 = dy.max(0.0) * dy.max(0.0);
            for (a, dx) in row.iter_mut().zip(&across) {
                let dx = if *dx > 0.0 { *dx } else { 0.0 };
                let d = ((dx * dx + dy2).sqrt() - radius) * by;
                *a = light[(d.max(0.0) as usize).min(STEPS)];
            }
        }
        self.stamp(&a, w, h, (x0, y0), c)
    }

    /// A blurred box-shadow of a rounded box, outside the box only (as browsers paint it). `square`:
    /// the top corners are square (the docked island).
    pub fn shadow(&self, kit: &Kit, r: Rect, radius: f32, square: bool, s: Shadow) -> Result<()> {
        if s.color.3 <= 0.0 {
            return Ok(());
        }
        let k = self.k;
        let sigma = s.blur / 2.0 * k;
        let m = (sigma * 3.0).ceil() + 1.0;
        let b = Rect::new(r.x - s.spread, r.y + s.y - s.spread, r.w + 2.0 * s.spread, r.h + 2.0 * s.spread);
        if b.w <= 0.0 || b.h <= 0.0 {
            return Ok(());
        }
        let br = if radius > 0.0 { (radius + s.spread).max(0.0) } else { 0.0 };
        // what falls on the picture, with room for the blur
        let x0 = (b.x * k - m).floor().max(-m);
        let y0 = (b.y * k - m).floor().max(-m * 2.0);
        let x1 = ((b.x + b.w) * k + m).ceil().min(self.w as f32 + m);
        let y1 = ((b.y + b.h) * k + m).ceil().min(self.h as f32 + m);
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        // The same box on the same part of a pixel has the same shadow wherever it stands, and the
        // open island's cards move with it: without this each was blurred again on every frame.
        let at = |v: f32| (v * k * 64.0).round() as i64;
        let (ax, ay) = (at(r.x), at(r.y));
        let (fx, fy) = (ax.div_euclid(64) as f32, ay.div_euclid(64) as f32);
        let mut key = [ax.rem_euclid(64) as u32, ay.rem_euclid(64) as u32, square as u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for (to, v) in key[3..].iter_mut().zip([r.w, r.h, radius, s.y, s.blur, s.spread, x0 - fx, y0 - fy, x1 - fx, y1 - fy]) {
            *to = v.to_bits();
        }
        if let Some(m) = kit.shadows.borrow().get(&key) {
            return self.stamp(&m.a, m.w, m.h, (x0, y0), s.color);
        }
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        // past the corners and the blur every column (and row) of the middle is the same one: the
        // shadow is worked out for a box without them, then they are put back
        let side = radius.max(br) * k + m + s.spread.abs() * k + 2.0;
        let from = (b.x * k + side - x0, b.y * k + side - y0);
        let (cx, cy) = (from.0.max(0.0) as usize + 1, from.1.max(0.0) as usize + 1);
        // (a box that runs off the picture is worked out as it is: its middle may not all be there)
        let cut = |len: f32, from: f32, c: usize, all: usize| Some((len * k - 2.0 * side - 4.0).max(0.0) as usize).filter(|d| from >= 0.0 && c + d < all).unwrap_or(0);
        let (dx, dy) = (cut(b.w, from.0, cx, w), cut(b.h, from.1, cy, h));
        let small = |r: Rect| Rect { w: r.w - dx as f32 / k, h: r.h - dy as f32 / k, ..r };
        let (b, inner, full, w, h) = (small(b), small(r), (w, h), w - dx, h - dy);
        let cover = |r: Rect, radius: f32| {
            let mut a = vec![0f32; w * h];
            for (y, row) in a.chunks_exact_mut(w).enumerate() {
                cover(r, radius, square, k, x0 + 0.5, y0 + y as f32 + 0.5, row);
            }
            a
        };
        let mut a = cover(b, br);
        blur::blur::<1>(&mut a, w, h, sigma);
        let mask: Vec<u8> = a.iter().zip(cover(inner, radius)).map(|(v, i)| (v * (1.0 - i) * 255.0 + 0.5) as u8).collect();
        let mask = if dx + dy > 0 {
            let mut all = Vec::with_capacity(full.0 * full.1);
            for y in 0..full.1 {
                let row = &mask[if y < cy { y } else { (y - dy.min(y - cy)).max(cy) } * w..][..w];
                all.extend_from_slice(&row[..cx.min(w)]);
                all.resize(all.len() + dx, row[cx.min(w - 1)]);
                all.extend_from_slice(&row[cx.min(w)..]);
            }
            all
        } else {
            mask
        };
        let (w, h) = full;
        self.stamp(&mask, w, h, (x0, y0), s.color)?;
        let mut all = kit.shadows.borrow_mut();
        // the island's own change size on the way and pile up: all go, and the cards' are made once more
        if all.len() >= 32 {
            all.clear();
        }
        all.insert(key, Rc::new(Mask { x: x0 as i32, y: y0 as i32, w, h, a: mask }));
        Ok(())
    }
}

/// How much of each device pixel of a row, the first one centred at (x, y), a rounded box (CSS px,
/// `k` device px each) covers.
fn cover(r: Rect, radius: f32, square: bool, k: f32, x: f32, y: f32, row: &mut [f32]) {
    let (hw, hh) = (r.w * k / 2.0, r.h * k / 2.0);
    let rad = if square && y < r.y * k + hh { 0.0 } else { (radius * k).min(hw).min(hh * if square { 2.0 } else { 1.0 }) };
    let (mid, dy) = (r.x * k + hw - x, (y - (r.y * k + hh)).abs() - hh + rad);
    for (i, c) in row.iter_mut().enumerate() {
        let dx = (i as f32 - mid).abs() - hw + rad;
        let (ox, oy) = (dx.max(0.0), dy.max(0.0));
        let d = (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - rad;
        *c = (0.5 - d).clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box that runs off the picture ended the app (2.5.0: the side panel in too short a window).
    #[test]
    fn a_shadow_may_run_off_the_picture() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        let s = Surface::new(&kit, 400, 240, 1.25).unwrap();
        let look = |blur| Shadow { y: 12.0, blur, spread: 0.0, color: Rgba(0.0, 0.0, 0.0, 0.4) };
        for at in (-40..40).map(|i| i as f32 * 9.7) {
            for size in [30.0, 180.0, 420.0, 900.0] {
                for blur in [4.0, 32.0] {
                    s.shadow(&kit, Rect::new(20.0, at, 200.0, size), 24.0, false, look(blur)).unwrap();
                    s.shadow(&kit, Rect::new(at, 20.0, size, 100.0), 24.0, false, look(blur)).unwrap();
                }
            }
        }
    }

    /// Windows 10 has no Segoe UI Variable: it ended the app at its first word (2.0.0 to 2.2.4).
    #[test]
    fn a_font_that_is_not_there_is_written_in_another() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut kit = Kit::new(1.0).unwrap();
        assert!(FAMILIES.iter().any(|f| installed(&kit.dw, *f).is_some()), "none of the page's fonts is on this computer");
        assert!(installed(&kit.dw, kit.family).is_some());
        let missing = w!("Not A Font Of This Computer");
        assert!(installed(&kit.dw, missing).is_none());
        kit.family = missing;
        let s = Surface::new(&kit, 200, 40, 1.0).unwrap();
        s.begin();
        s.text(&kit, "9:41 PM", font(20.0, 600), 4.0, 4.0, 0.0, 190.0, false, Rgba(255.0, 255.0, 255.0, 1.0)).unwrap();
        s.end().unwrap();
        assert!(kit.masks.borrow().values().any(|m| m.a.iter().any(|v| *v > 100)), "nothing is written");
        assert!(kit.measure("9:41 PM", font(20.0, 600)) > 20.0);
    }
}
