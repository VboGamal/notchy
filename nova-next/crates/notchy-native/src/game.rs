// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Over a full-screen game: its frames a second and the temperatures, only the figures, with nothing
//! behind them, and clicks go through. Nothing is put into the game: Windows' own graphics kernel
//! counts each program's frames, the way Task Manager reads the graphics card. Asked once a second,
//! and only while a game is there: the window and the counters go with it.
use std::time::Instant;

use windows::{
    core::{w, Result, HSTRING, PCWSTR, PWSTR},
    Wdk::Graphics::Direct3D::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Performance::*, Registry::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

use crate::{boost, paint::*};

/// In CSS px.
pub const SIZE_OF: (f32, f32) = (260.0, 26.0);
/// Too warm: said in red.
const HOT: u32 = 88;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Figures {
    /// None: the game doesn't let itself be asked, or counts none
    pub fps: Option<u32>,
    pub gpu: Option<u32>,
    pub cpu: Option<u32>,
}

pub fn draw(kit: &Kit, s: &Surface, v: &Figures) -> Result<()> {
    const MINT: Rgba = Rgba(125.0, 242.0, 200.0, 1.0);
    const RED: Rgba = Rgba(255.0, 105.0, 97.0, 1.0);
    const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
    let f = Font { size: 13.0, weight: 700, spacing: 0.0, tabular: true, mono: false };
    let heat = |t: Option<u32>| t.map(|t| (format!("{t}°"), if t >= HOT { RED } else { WHITE }));
    let words: Vec<(String, Rgba, f32)> = [
        v.fps.map(|n| vec![(n.to_string(), MINT, 4.0), ("FPS".into(), WHITE, 14.0)]),
        heat(v.gpu).map(|(t, c)| vec![("GPU".into(), WHITE, 4.0), (t, c, 14.0)]),
        heat(v.cpu).map(|(t, c)| vec![("CPU".into(), WHITE, 4.0), (t, c, 14.0)]),
    ].into_iter().flatten().flatten().collect();
    let wide: f32 = words.iter().map(|(t, _, gap)| kit.measure(t, f) + gap).sum::<f32>() - 14.0;
    let (mut x, y) = ((SIZE_OF.0 - wide) / 2.0, (SIZE_OF.1 - kit.line(f)) / 2.0);
    s.begin();
    for (t, c, gap) in &words {
        // a thin dark line around each letter, so it is read over any picture
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7), (0.0, 2.0)] {
            s.text(kit, t, f, x + dx, y + dy, 0.0, 200.0, false, Rgba(0.0, 0.0, 0.0, 0.34))?;
        }
        s.text(kit, t, f, x, y, 0.0, 200.0, false, *c)?;
        x += kit.measure(t, f) + gap;
    }
    s.end()
}

/// Whether a full-screen program is a game: Windows keeps a list of the ones it saw (`known`: a
/// program's path, or only its folder's name), and stores have folders of their own. The stores' own
/// windows are in there too, and are none.
fn is_game(path: &str, known: &[String]) -> bool {
    let path = path.to_lowercase();
    if [r"\epic games\launcher\", r"\epic games\epic online services\", r"\riot games\riot client\"].iter().any(|n| path.contains(n)) {
        return false;
    }
    let folders: Vec<_> = path.split('\\').collect();
    let among = |name: &str| folders[..folders.len() - 1].contains(&name);
    ["games", "steamapps", "epic games", "xboxgames", "riot games"].iter().any(|n| among(n)) || known.iter().any(|k| *k == path || among(k))
}

fn known() -> Vec<String> {
    let mut list = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"System\GameConfigStore\Children"), None, KEY_READ, &mut key).is_err() {
            return list;
        }
        for i in 0.. {
            let (mut name, mut len) = ([0u16; 256], 256);
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            for value in [w!("MatchedExeFullPath"), w!("ExeParentDirectory")] {
                let (mut text, mut size) = ([0u16; 1024], 2048);
                if RegGetValueW(key, PCWSTR(name.as_ptr()), value, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as *mut _), Some(&mut size)).is_ok() {
                    list.push(String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]).to_lowercase());
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    list.retain(|l| !l.is_empty());
    list
}

/// Frames a second from each engine's count, then and now: the busiest one's.
fn rate(was: &[[u32; 2]], now: &[[u32; 2]], secs: f32) -> Option<u32> {
    if was.len() != now.len() {
        return None;
    }
    let most = was.iter().zip(now).flat_map(|(a, b)| [b[0].wrapping_sub(a[0]), b[1].wrapping_sub(a[1])]).max()?;
    Some((most as f32 / secs).round() as u32).filter(|n| (1..2000).contains(n))
}

struct Counters {
    game: Option<HANDLE>,
    cards: Vec<D3DKMT_ADAPTERINFO>,
    heat: (PDH_HQUERY, PDH_HCOUNTER),
    was: (Vec<[u32; 2]>, Instant),
}
impl Counters {
    fn new(pid: u32) -> Counters {
        let mut cards = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: cards.as_mut_ptr() };
        let mut heat = Default::default();
        let n = unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut heat) != 0 {
                heat = Default::default();
            }
            if D3DKMTEnumAdapters2(&mut e).is_ok() { e.NumAdapters as usize } else { 0 }
        };
        let mut c = Counters { game: unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) }.ok(), cards: cards[..n].to_vec(), heat: (heat, Default::default()), was: (vec![], Instant::now()) };
        unsafe { PdhAddEnglishCounterW(c.heat.0, w!(r"\Thermal Zone Information(*)\Temperature"), 0, &mut c.heat.1) };
        c.was.0 = c.frames();
        c
    }
    /// What each engine was given so far for this game: frames for the desktop's own drawing, and ones
    /// straight to the screen.
    fn frames(&self) -> Vec<[u32; 2]> {
        let Some(game) = self.game else { return vec![] };
        let mut all = Vec::new();
        for card in &self.cards {
            for id in 0..32 {
                let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_PROCESS_NODE, AdapterLuid: card.AdapterLuid, hProcess: game, ..Default::default() };
                q.Anonymous.QueryProcessNode.NodeId = id;
                // the binding says const, but the answer is written there
                if unsafe { D3DKMTQueryStatistics(&raw mut q) }.is_err() {
                    break;
                }
                let p = unsafe { q.QueryResult.ProcessNodeInformation }.PacketStatistics.QueuePacket;
                all.push([p[7].PacketSubmited, p[D3DKMT_MmIoFlipCommandBuffer.0 as usize].PacketSubmited]);
            }
        }
        all
    }
    fn gpu(&self) -> Option<u32> {
        self.cards.iter().filter_map(|c| {
            let mut p = D3DKMT_ADAPTER_PERFDATA::default();
            let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: c.hAdapter, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &mut p as *mut _ as *mut _, PrivateDriverDataSize: size_of_val(&p) as u32 };
            // in tenths
            unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok().then_some(p.Temperature / 10)
        }).max().filter(|t| (1..150).contains(t))
    }
    /// The processor's own sensors need a driver; Windows' sensor beside it doesn't.
    fn cpu(&self) -> Option<u32> {
        unsafe {
            if PdhCollectQueryData(self.heat.0) != 0 {
                return None;
            }
            let (mut size, mut n) = (0, 0);
            PdhGetFormattedCounterArrayW(self.heat.1, PDH_FMT_LONG, &mut size, &mut n, None);
            let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); size as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1];
            if size == 0 || PdhGetFormattedCounterArrayW(self.heat.1, PDH_FMT_LONG, &mut size, &mut n, Some(items.as_mut_ptr())) != 0 {
                return None;
            }
            // in kelvin
            items[..n as usize].iter().map(|i| i.FmtValue.Anonymous.longValue - 273).max().filter(|t| (1..150).contains(t)).map(|t| t as u32)
        }
    }
    fn read(&mut self) -> Figures {
        let (frames, now) = (self.frames(), Instant::now());
        let fps = rate(&self.was.0, &frames, (now - self.was.1).as_secs_f32().max(0.001));
        self.was = (frames, now);
        Figures { fps, gpu: self.gpu(), cpu: self.cpu() }
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            if let Some(h) = self.game {
                let _ = CloseHandle(h);
            }
            for c in &self.cards {
                let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: c.hAdapter });
            }
            PdhCloseQuery(self.heat.0);
        }
    }
}

/// The figures over one game.
pub struct Over {
    hwnd: HWND,
    s: Surface,
    counters: Counters,
    pub shown: Option<Figures>,
}
impl Over {
    /// `at`: the middle of the screen's top edge, in its own pixels.
    pub fn new(kit: &Kit, k: f32, at: (i32, i32), pid: u32) -> Result<Over> {
        let (w, h) = ((SIZE_OF.0 * k).ceil() as i32, (SIZE_OF.1 * k).ceil() as i32);
        let s = Surface::new(kit, w, h, k)?;
        let hwnd = unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            // there already the second time
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: inst, lpszClassName: w!("NotchyGame"), ..Default::default() });
            CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, w!("NotchyGame"), &HSTRING::new(), WS_POPUP, at.0 - w / 2, at.1, w, h, None, None, Some(inst), None)?
        };
        Ok(Over { hwnd, s, counters: Counters::new(pid), shown: None })
    }
    /// Once a second; the screen is touched only when a figure changed.
    pub fn tick(&mut self, kit: &Kit) -> Result<()> {
        let v = self.counters.read();
        if self.shown == Some(v) {
            return Ok(());
        }
        draw(kit, &self.s, &v)?;
        let (size, zero) = (SIZE { cx: self.s.w, cy: self.s.h }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        unsafe {
            UpdateLayeredWindow(self.hwnd, None, None, Some(&size), Some(self.s.dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA)?;
            if self.shown.is_none() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
        self.shown = Some(v);
        Ok(())
    }
}
impl Drop for Over {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// The process of the window in front, when it is a game.
pub fn in_front(front: HWND) -> Option<u32> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(front, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let path = boost::program(p);
        let _ = CloseHandle(p);
        path.is_some_and(|p| is_game(&p, &known())).then_some(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_game() {
        let known = ["c:\\stuff\\race\\race.exe".to_string(), "grand race v".into()];
        for (path, game) in [("C:\\Stuff\\Race\\Race.exe", true), ("E:\\Grand Race V\\play.exe", true), ("D:\\Games\\X\\x.exe", true), ("C:\\Program Files (x86)\\Steam\\steamapps\\common\\y\\y.exe", true), ("C:\\Program Files\\Google\\Chrome\\chrome.exe", false), ("C:\\Tools\\games", false), ("C:\\Program Files (x86)\\Epic Games\\Launcher\\Portal\\Binaries\\Win64\\EpicGamesLauncher.exe", false), ("C:\\Riot Games\\Riot Client\\RiotClientServices.exe", false), ("C:\\Program Files\\Epic Games\\Fortnite\\f.exe", true)] {
            assert_eq!(is_game(path, &known), game, "{path}");
        }
    }

    #[test]
    fn counts_frames() {
        assert_eq!(rate(&[[10, 0], [5, 3]], &[[154, 0], [5, 9]], 1.0), Some(144));
        assert_eq!(rate(&[[0, u32::MAX - 9]], &[[0, 50]], 0.5), Some(120));
        // stopped, just begun, or not to be asked
        assert_eq!((rate(&[[7, 7]], &[[7, 7]], 1.0), rate(&[], &[[7, 7]], 1.0), rate(&[], &[], 1.0)), (None, None, None));
    }
}
