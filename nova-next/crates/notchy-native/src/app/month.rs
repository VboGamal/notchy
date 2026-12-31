// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The calendar of the date field: Windows' own month, in the dark as the browser's.
//! shortcut: its arrows and title keep the old Windows look, draw a month here if that is ever minded
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, WindowsAndMessaging::*},
    },
};

pub struct Month(pub HWND);
impl Month {
    /// `date`: month, day, year; it opens on today until all three are there.
    pub fn open(owner: HWND, (x, y): (i32, i32), k: f32, date: [u32; 3]) -> Option<Month> {
        unsafe {
            let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_DATE_CLASSES });
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("SysMonthCal32"), None, WS_POPUP | WINDOW_STYLE((MCS_NOTODAYCIRCLE | MCS_SHORTDAYSOFWEEK) as u32), x, y, 0, 0, Some(owner), None, Some(GetModuleHandleW(None).ok()?.into()), None).ok()?;
            let tell = |m: u32, a: usize, b: isize| SendMessageW(h, m, Some(WPARAM(a)), Some(LPARAM(b)));
            // its own colours are only taken without the theme
            let _ = SetWindowTheme(h, w!(""), w!(""));
            for (part, c) in [(MCSC_BACKGROUND, 0x2b2b2b), (MCSC_MONTHBK, 0x2b2b2b), (MCSC_TEXT, 0xf2f2f2), (MCSC_TITLEBK, 0xd77800), (MCSC_TITLETEXT, 0xffffff), (MCSC_TRAILINGTEXT, 0x808080)] {
                tell(MCM_SETCOLOR, part as usize, c);
            }
            let font = CreateFontW(-(13.0 * k) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            tell(WM_SETFONT, font.0 as usize, 0);
            let [m, d, year] = date.map(|v| v as u16);
            if m > 0 && d > 0 && year > 0 {
                // a date it can't show is refused, and it stays on today
                let at = SYSTEMTIME { wYear: year, wMonth: m, wDay: d, ..Default::default() };
                tell(MCM_SETCURSEL, 0, &at as *const _ as isize);
            }
            let mut r = RECT::default();
            tell(MCM_GETMINREQRECT, 0, &mut r as *mut _ as isize);
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as *const _, 4);
            let _ = SetWindowPos(h, None, x, y, r.right + (12.0 * k) as i32, r.bottom + (8.0 * k) as i32, SWP_NOZORDER | SWP_SHOWWINDOW);
            Some(Month(h))
        }
    }
}
impl Drop for Month {
    fn drop(&mut self) {
        unsafe {
            let font = SendMessageW(self.0, WM_GETFONT, None, None);
            let _ = DestroyWindow(self.0);
            let _ = DeleteObject(HGDIOBJ(font.0 as *mut _));
        }
    }
}

/// The day a WM_NOTIFY says was picked: year << 16 | month << 8 | day.
pub unsafe fn picked(lp: LPARAM) -> Option<usize> {
    let n = &*(lp.0 as *const NMHDR);
    (n.code == MCN_SELECT).then(|| {
        let d = (*(lp.0 as *const NMSELCHANGE)).stSelStart;
        (d.wYear as usize) << 16 | (d.wMonth as usize) << 8 | d.wDay as usize
    })
}
