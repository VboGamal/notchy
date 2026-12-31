// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! A part of the screen to an mp4: Windows' own capture, the graphics card's H.264 and AAC, in a
//! process of its own (`--record`), so the island stays as light as it was.
//! It stops when its standard input ends: at the island's word, and if the island is gone.
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use windows::{
    core::{w, Interface, Result, HSTRING},
    Graphics::{
        Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, HANDLE, HMODULE, HWND, LPARAM, RECT, WPARAM},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIDevice},
            Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        },
        Media::{Audio::*, MediaFoundation::*},
        System::{
            Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL},
            DataExchange::*,
            LibraryLoader::LoadLibraryW,
            Memory::*,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
            SystemInformation::GetLocalTime,
            Threading::GetCurrentThreadId,
            WinRT::{
                Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
                Graphics::Capture::IGraphicsCaptureItemInterop,
                RoInitialize, RO_INIT_MULTITHREADED,
            },
        },
        UI::{
            HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
            Shell::{FOLDERID_Videos, SHGetKnownFolderPath, DROPFILES, KF_FLAG_CREATE},
            WindowsAndMessaging::*,
        },
    },
};

use crate::area::{self, Choice};

// shortcut: 30 pictures a second, enough to send; 60 if a game's video should be as smooth as the game
const FPS: u32 = 30;
const RATE: u32 = 48_000;
/// 100 ns
const SECOND: i64 = 10_000_000;

/// The smallest part, px a side: graphics cards' encoders take no less.
const LEAST: i32 = 160;

/// The encoder takes even sizes only, and the part has to be on one screen.
pub fn fit(r: RECT, screen: RECT) -> Option<RECT> {
    let (l, t) = (r.left.max(screen.left), r.top.max(screen.top));
    let (w, h) = ((r.right.min(screen.right) - l) & !1, (r.bottom.min(screen.bottom) - t) & !1);
    (w >= LEAST && h >= LEAST).then_some(RECT { left: l, top: t, right: l + w, bottom: t + h })
}

/// `--record <file> [<left,top,right,bottom> <sound 0|1> <mic 0|1>]`: without a part it is asked for.
/// Says "on" at the first picture.
pub fn run(args: &[String]) -> Result<()> {
    let file = args.first().ok_or(E_INVALIDARG)?;
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    unsafe {
        // the part is in the screen's own pixels
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // the first look makes this thread's queue, for the message below
        let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
        let main = GetCurrentThreadId();
        std::thread::spawn(move || {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            s.store(true, Ordering::Relaxed);
            let _ = PostThreadMessageW(main, WM_QUIT, WPARAM(0), LPARAM(0));
        });
        RoInitialize(RO_INIT_MULTITHREADED)?;
        // Windows' N editions have these two only with the Media Feature Pack; the app opens without them (build.rs)
        for dll in [w!("mfplat.dll"), w!("mfreadwrite.dll")] {
            LoadLibraryW(dll)?;
        }
        MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
        let c = if let [_, part, sound, mic, ..] = args {
            let n: Vec<i32> = part.split(',').filter_map(|v| v.parse().ok()).collect();
            let &[left, top, right, bottom] = &n[..] else { return Err(E_INVALIDARG.into()) };
            Choice { part: RECT { left, top, right, bottom }, sound: sound == "1", mic: mic == "1" }
        } else {
            // the encoder takes a second to wake up: meanwhile
            let warm = std::thread::spawn(warm_up);
            let c = area::choose(&stop)?;
            let _ = warm.join();
            let Some(c) = c else { return Ok(()) };
            c
        };
        record(c, file, &stop)
    }
}

/// A recording of nothing, so the drivers are loaded when the real one starts.
fn warm_up() {
    let file = std::env::temp_dir().join(format!("notchy-{}.mp4", std::process::id()));
    unsafe {
        let _ = Ear::new(true);
        let _ = device().and_then(|(dev, _)| Writer::new(&dev, &file.to_string_lossy(), (LEAST as u32, LEAST as u32), true));
    }
    let _ = std::fs::remove_file(file);
}

unsafe fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut dev, mut ctx) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
    let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
    let _ = ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    Ok((dev, ctx))
}
unsafe fn record(Choice { part, sound, mic }: Choice, file: &str, stop: &AtomicBool) -> Result<()> {
    let screen = MonitorFromRect(&part, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    GetMonitorInfoW(screen, &mut info).ok()?;
    let part = fit(part, info.rcMonitor).ok_or(E_INVALIDARG)?;
    let (w, h) = ((part.right - part.left) as u32, (part.bottom - part.top) as u32);

    let (dev, ctx) = device()?;
    let mut out = Writer::new(&dev, file, (w, h), sound || mic)?;

    // the screen, as Windows hands it to recorders
    let item: GraphicsCaptureItem = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(screen)?;
    let rt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
    let session: GraphicsCaptureSession = pool.CreateCaptureSession(&item)?;
    // no yellow frame around the screen, where Windows can leave it out
    let _ = session.SetIsBorderRequired(false);
    session.StartCapture()?;

    let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, ..Default::default() };
    let mut last = None;
    dev.CreateTexture2D(&desc, None, Some(&mut last))?;
    let last = last.unwrap();
    let from = D3D11_BOX { left: (part.left - info.rcMonitor.left) as u32, top: (part.top - info.rcMonitor.top) as u32, front: 0, right: (part.right - info.rcMonitor.left) as u32, bottom: (part.bottom - info.rcMonitor.top) as u32, back: 1 };

    let mut heard: Vec<Ear> = [(sound, true), (mic, false)].into_iter().filter(|(on, _)| *on).filter_map(|(_, speakers)| Ear::new(speakers).ok()).collect();
    // by both clocks: the pictures' and the sound's
    let mut start: Option<(Instant, i64)> = None;
    let (mut frames, mut played) = (0i64, 0i64);
    let mut go = || -> Result<()> {
        while !stop.load(Ordering::Relaxed) {
            // the newest picture; the screen sends one only when it changes
            while let Ok(f) = pool.TryGetNextFrame() {
                let t: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                ctx.CopySubresourceRegion(&last, 0, 0, 0, 0, &t, 0, Some(&from));
                let _ = f.Close();
                if start.is_none() {
                    start = Some((Instant::now(), ticks()));
                    // the island's clock starts with the video
                    println!("on");
                }
            }
            heard.iter_mut().for_each(|e| e.listen(start.map(|s| s.1)));
            let Some((t0, _)) = start else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            let at = t0.elapsed();
            // the pictures' times are from the clock: a slow moment leaves some out and stays in step with the sound
            let due = at.as_micros() as i64 * FPS as i64 / 1_000_000;
            if due >= frames {
                out.picture(&ctx, &last, due)?;
                frames = due + 1;
            }
            // a tenth of a second behind, so what was heard has arrived
            let ready = (at.as_micros() as i64 - 100_000) * RATE as i64 / 1_000_000;
            if (sound || mic) && ready - played >= RATE as i64 / 50 {
                let mut v = vec![0; (ready - played) as usize * 2];
                heard.iter_mut().for_each(|e| e.heard.take(&mut v));
                out.sound(&v, played)?;
                played = ready;
            }
            let next = Duration::from_micros((frames * 1_000_000 / FPS as i64) as u64);
            std::thread::sleep(next.saturating_sub(t0.elapsed()).clamp(Duration::from_millis(1), Duration::from_millis(20)));
        }
        Ok(())
    };
    // whatever ends it, what was recorded is kept
    let ended = go();
    let _ = session.Close();
    let _ = pool.Close();
    out.writer.Finalize()?;
    if start.is_none() { ended.and(Err(E_FAIL.into())) } else { Ok(()) }
}

struct Writer {
    writer: IMFSinkWriter,
    room: IMFVideoSampleAllocatorEx,
    video: u32,
    audio: u32,
    // the encoder's hold on the graphics card
    _card: IMFDXGIDeviceManager,
}
impl Writer {
    unsafe fn new(dev: &ID3D11Device, file: &str, (w, h): (u32, u32), sound: bool) -> Result<Writer> {
        let (mut token, mut card) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut card)?;
        let card = card.unwrap();
        card.ResetDevice(dev, token)?;
        let mut a = None;
        MFCreateAttributes(&mut a, 3)?;
        let a = a.unwrap();
        a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &card)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(file), None, &a)?;

        let picture = |format| -> Result<IMFMediaType> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, format)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?;
            t.SetUINT64(&MF_MT_FRAME_RATE, (FPS as u64) << 32 | 1)?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            Ok(t)
        };
        let to = picture(&MFVideoFormat_H264)?;
        to.SetUINT32(&MF_MT_AVG_BITRATE, bits(w, h))?;
        let video = writer.AddStream(&to)?;
        let from = picture(&MFVideoFormat_ARGB32)?;
        writer.SetInputMediaType(video, &from, None)?;

        let mut audio = 0;
        if sound {
            let tone = |format| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                t.SetGUID(&MF_MT_SUBTYPE, format)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                Ok(t)
            };
            let to = tone(&MFAudioFormat_AAC)?;
            to.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 20_000)?;
            audio = writer.AddStream(&to)?;
            let from = tone(&MFAudioFormat_PCM)?;
            from.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            from.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4)?;
            writer.SetInputMediaType(audio, &from, None)?;
        }

        // pictures the encoder gives back once it is done with them
        let mut room = None;
        MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut room as *mut _ as *mut _)?;
        let room: IMFVideoSampleAllocatorEx = room.unwrap();
        room.SetDirectXManager(&card)?;
        room.InitializeSampleAllocatorEx(4, 16, None, &from)?;
        writer.BeginWriting()?;
        Ok(Writer { writer, room, video, audio, _card: card })
    }

    unsafe fn picture(&mut self, ctx: &ID3D11DeviceContext, from: &ID3D11Texture2D, n: i64) -> Result<()> {
        let s = match self.room.AllocateSample() {
            Ok(s) => s,
            // the encoder is behind: this one is left out
            Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(()),
            Err(e) => return Err(e),
        };
        let b = s.GetBufferByIndex(0)?;
        let d: IMFDXGIBuffer = b.cast()?;
        let mut t: Option<ID3D11Texture2D> = None;
        d.GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as *mut _)?;
        ctx.CopySubresourceRegion(&t.unwrap(), d.GetSubresourceIndex()?, 0, 0, 0, from, 0, None);
        b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
        s.SetSampleTime(n * SECOND / FPS as i64)?;
        s.SetSampleDuration(SECOND / FPS as i64)?;
        self.writer.WriteSample(self.video, &s)
    }

    unsafe fn sound(&mut self, v: &[i16], at: i64) -> Result<()> {
        let b = MFCreateMemoryBuffer(v.len() as u32 * 2)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(v.as_ptr() as *const u8, p, v.len() * 2);
        b.Unlock()?;
        b.SetCurrentLength(v.len() as u32 * 2)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(at * SECOND / RATE as i64)?;
        s.SetSampleDuration(v.len() as i64 / 2 * SECOND / RATE as i64)?;
        self.writer.WriteSample(self.audio, &s)
    }
}

/// About 7.5 Mbit/s for a full HD screen: 55 MB a minute.
fn bits(w: u32, h: u32) -> u32 {
    ((w * h) as f32 * FPS as f32 * 0.12).max(2e6) as u32
}

/// The speakers' sound, or the microphone's: 48 kHz, two channels.
struct Ear {
    client: IAudioClient,
    get: IAudioCaptureClient,
    heard: Heard,
}
impl Ear {
    unsafe fn new(speakers: bool) -> Result<Ear> {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        // shortcut: the device that is the default at the start; one plugged in later is not followed
        let client: IAudioClient = en.GetDefaultAudioEndpoint(if speakers { eRender } else { eCapture }, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if speakers { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, SECOND, 0, &f, None)?;
        let get = client.GetService()?;
        client.Start()?;
        Ok(Ear { client, get, heard: Heard::default() })
    }

    /// What came since the last time, by the clock from `start` on. A device that is gone is silent from there on.
    unsafe fn listen(&mut self, start: Option<i64>) {
        while self.get.GetNextPacketSize().unwrap_or(0) > 0 {
            let (mut p, mut n, mut flags, mut at) = (std::ptr::null_mut(), 0, 0, 0);
            if self.get.GetBuffer(&mut p, &mut n, &mut flags, None, Some(&mut at)).is_err() {
                return;
            }
            if let Some(start) = start {
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let v = if silent { &[][..] } else { std::slice::from_raw_parts(p as *const i16, n as usize * 2) };
                self.heard.put((at as i64 - start) * RATE as i64 / SECOND, v);
            }
            let _ = self.get.ReleaseBuffer(n);
        }
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// Now, by the clock the sound's times are in.
fn ticks() -> i64 {
    let (mut now, mut each) = (0, 0);
    unsafe {
        let _ = QueryPerformanceCounter(&mut now);
        let _ = QueryPerformanceFrequency(&mut each);
    }
    (now as i128 * SECOND as i128 / each as i128) as i64
}

/// What was heard and is not in the video yet: it goes on up to `end`, frames from the start.
/// Speakers send nothing while nothing plays, so what comes is put where its own time says.
#[derive(Default)]
struct Heard {
    v: VecDeque<i16>,
    end: i64,
}
impl Heard {
    fn put(&mut self, at: i64, v: &[i16]) {
        // the two clocks are never quite the same: a hundredth of a second between them is left be
        let off = at - self.end;
        let off = if off.abs() < RATE as i64 / 100 && !self.v.is_empty() { 0 } else { off };
        self.v.extend(std::iter::repeat_n(0, off.max(0) as usize * 2));
        let v = &v[((-off).max(0) as usize * 2).min(v.len())..];
        self.v.extend(v);
        self.end += off.max(0) + v.len() as i64 / 2;
    }
    /// Adds the next of it to `out`; what has not come is silence.
    fn take(&mut self, out: &mut [i16]) {
        let n = self.v.len().min(out.len());
        out.iter_mut().zip(self.v.drain(..n)).for_each(|(o, v)| *o = o.saturating_add(v));
        self.end += (out.len() - n) as i64 / 2;
    }
}

// ---- the island's end ----
pub enum News {
    /// the first picture is taken
    On,
    Saved,
    /// left without recording
    Left,
    Failed,
}

/// A recording, from the choice of its part to the finished file.
pub struct Take {
    pub file: PathBuf,
    pub since: Option<Instant>,
    /// it goes on as long as this is held
    pub go: Option<ChildStdin>,
    /// told to stop; the file is being finished
    pub stopped: bool,
}
impl Take {
    pub fn start(tell: impl Fn(News) + Send + 'static) -> std::io::Result<Take> {
        let file = new_file()?;
        // no console window of its own
        let mut child = Command::new(std::env::current_exe()?).arg("--record").arg(&file).stdin(Stdio::piped()).stdout(Stdio::piped()).creation_flags(0x0800_0000).spawn()?;
        // it takes the keyboard, for Esc
        let _ = unsafe { AllowSetForegroundWindow(child.id()) };
        let (go, said, to) = (child.stdin.take(), child.stdout.take(), file.clone());
        std::thread::spawn(move || {
            if said.and_then(|s| BufReader::new(s).lines().next()).is_some_and(|l| l.is_ok()) {
                tell(News::On);
            }
            let ok = child.wait().is_ok_and(|s| s.success());
            tell(match (ok, to.exists()) {
                (true, true) => News::Saved,
                (true, false) => News::Left,
                _ => News::Failed,
            });
        });
        Ok(Take { file, since: None, go, stopped: false })
    }
    pub fn stop(&mut self) {
        (self.go, self.stopped) = (None, true);
    }
}

/// Videos\Notchy\2026-12-24 11-52-10.mp4
fn new_file() -> std::io::Result<PathBuf> {
    let videos = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_CREATE, None).map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            PathBuf::from(s)
        })?
    };
    let dir = videos.join("Notchy");
    std::fs::create_dir_all(&dir)?;
    let t = unsafe { GetLocalTime() };
    Ok(dir.join(format!("{}-{:02}-{:02} {:02}-{:02}-{:02}.mp4", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)))
}

/// The files themselves to the clipboard, to be pasted in a chat or a folder.
pub fn copy(hwnd: HWND, files: &[PathBuf]) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<u16> = files.iter().flat_map(|f| f.as_os_str().encode_wide().chain([0])).chain([0]).collect();
    let head = DROPFILES { pFiles: std::mem::size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    unsafe {
        if !nova_sys::clip::open_for(Some(hwnd)) {
            return Err(windows::core::Error::from_thread());
        }
        let done = (|| {
            EmptyClipboard()?;
            let m = GlobalAlloc(GMEM_MOVEABLE, head.pFiles as usize + name.len() * 2)?;
            let p = GlobalLock(m) as *mut u8;
            std::ptr::write_unaligned(p as *mut DROPFILES, head);
            std::ptr::copy_nonoverlapping(name.as_ptr() as *const u8, p.add(head.pFiles as usize), name.len() * 2);
            let _ = GlobalUnlock(m);
            // CF_HDROP; the memory is the clipboard's from here on
            SetClipboardData(15, Some(HANDLE(m.0)))?;
            Ok(())
        })();
        let _ = CloseClipboard();
        done
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_the_encoder_takes() {
        let screen = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let at = |left, top, right, bottom| fit(RECT { left, top, right, bottom }, screen).map(|r| (r.left, r.top, r.right, r.bottom));
        assert_eq!(at(-20, 11, 301, 212), Some((0, 11, 300, 211)));
        assert_eq!(at(1700, 0, 2500, 1080), Some((1700, 0, 1920, 1080)));
        assert_eq!((at(10, 10, 150, 400), at(2000, 0, 2400, 400)), (None, None));
    }

    #[test]
    fn sound_is_put_where_its_time_says() {
        let (mut a, mut b) = (Heard::default(), Heard::default());
        // before the start, on it, right after it, and after a second of nothing
        a.put(-2, &[1, 1, 2, 2, 3, 3]);
        a.put(1, &[4, 4]);
        let mut out = [0; 8];
        a.take(&mut out);
        assert_eq!(out, [3, 3, 4, 4, 0, 0, 0, 0]);
        a.put(RATE as i64, &[30_000, 5]);
        b.put(RATE as i64, &[30_000, 5]);
        b.take(&mut [0; 8]);
        let mut out = vec![0; RATE as usize * 2];
        a.take(&mut out);
        b.take(&mut out);
        let i = (RATE as usize - 4) * 2;
        assert_eq!((out.iter().position(|v| *v != 0), &out[i..i + 3]), (Some(i), &[i16::MAX, 10, 0][..]));
        // a clock a little off is let be
        a.put(RATE as i64 + 4, &[1; 8]);
        a.put(RATE as i64 + 20, &[2; 2]);
        assert_eq!(a.v, [1, 1, 1, 1, 1, 1, 1, 1, 2, 2]);
    }
}
