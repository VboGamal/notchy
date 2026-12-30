//! The default speaker's volume and mute (Audio in NovaHelper.cs). Which device is the default is
//! asked on every call, so switching to headphones is followed without any extra work.
use std::{cell::RefCell, sync::atomic::{AtomicU32, Ordering::Relaxed}};

use windows::{
    core::{GUID, HSTRING},
    Win32::{
        Media::Audio::{eMultimedia, eRender, EDataFlow, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        System::Com::{CoCreateInstance, CLSCTX_ALL},
    },
};

/// Another speaker was found to be the default: what is kept of the last one is of no use.
static SPEAKER: AtomicU32 = AtomicU32::new(0);

/// Asks the default speaker's (or microphone's) volume control. It is kept as long as the default
/// stays the same: making one takes six times as long as asking it, and it is asked all day.
fn endpoint<T>(flow: EDataFlow, ask: impl FnOnce(&IAudioEndpointVolume) -> windows::core::Result<T>) -> windows::core::Result<T> {
    type Kept = Option<(IMMDeviceEnumerator, HSTRING, IAudioEndpointVolume)>;
    thread_local!(static KEPT: RefCell<[Kept; 2]> = const { RefCell::new([None, None]) });
    let i = (flow == eCapture) as usize;
    // out of its place while it is used, and not put back after an error: the device went, or
    // Windows' sound service did, and the next call starts anew
    let mut kept = KEPT.with_borrow_mut(|all| all[i].take());
    unsafe {
        let en = match &kept {
            Some(k) => k.0.clone(),
            None => {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?
            }
        };
        let dev = en.GetDefaultAudioEndpoint(flow, eMultimedia)?;
        let p = dev.GetId()?;
        let id = p.to_hstring();
        CoTaskMemFree(Some(p.0 as _));
        if kept.as_ref().is_none_or(|k| k.1 != id) {
            kept = Some((en, id, dev.Activate(CLSCTX_ALL, None)?));
            if flow == eRender {
                SPEAKER.fetch_add(1, Relaxed);
            }
        }
        let k = kept.unwrap();
        let answer = ask(&k.2)?;
        KEPT.with_borrow_mut(|all| all[i] = Some(k));
        Ok(answer)
    }
}

/// How loud what is played is now, 0 to 1. The meter is kept: it is asked for at every step of the sound line.
pub fn peak() -> windows::core::Result<f32> {
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    thread_local!(static METER: RefCell<Option<(u32, IAudioMeterInformation)>> = const { RefCell::new(None) });
    METER.with_borrow_mut(|m| {
        // (the meter of a speaker that is no longer the default answers on, with silence)
        let speaker = SPEAKER.load(Relaxed);
        if m.as_ref().is_none_or(|m| m.0 != speaker) {
            unsafe {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                *m = Some((speaker, en.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?));
            }
        }
        let level = unsafe { m.as_ref().unwrap().1.GetPeakValue() };
        // the device went: ask anew next time
        if level.is_err() {
            *m = None;
        }
        level
    })
}

pub fn volume() -> windows::core::Result<f32> {
    endpoint(eRender, |e| unsafe { e.GetMasterVolumeLevelScalar() })
}

pub fn muted() -> windows::core::Result<bool> {
    endpoint(eRender, |e| unsafe { Ok(e.GetMute()?.as_bool()) })
}

pub fn set_volume(v: f32) -> windows::core::Result<()> {
    endpoint(eRender, |e| unsafe { e.SetMasterVolumeLevelScalar(v, &GUID::zeroed()) })
}

pub fn set_mute(m: bool) -> windows::core::Result<()> {
    endpoint(eRender, |e| unsafe { e.SetMute(m, &GUID::zeroed()) })
}

// my version: the speakers and microphones, and making one the default (for every app).
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{eCapture, DEVICE_STATE_ACTIVE},
        System::Com::{CoInitializeEx, CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc, COINIT_MULTITHREADED, STGM_READ},
    },
};

/// PKEY_Device_FriendlyName ("Speakers (Realtek)", "AirPods Pro")
const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

/// One device: its Windows id, its name, and whether it is the default now.
pub struct Device {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// The active speakers (`mic` false) or microphones, the default one marked.
pub fn devices(mic: bool) -> windows::core::Result<Vec<Device>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let flow = if mic { eCapture } else { eRender };
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let default = en.GetDefaultAudioEndpoint(flow, eMultimedia).and_then(|d| d.GetId()).map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        }).unwrap_or_default();
        let list = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            let dev = list.Item(i)?;
            let p = dev.GetId()?;
            let id = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            let name = dev.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&FRIENDLY_NAME)).and_then(|v| PropVariantToStringAlloc(&v)).map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            }).unwrap_or_else(|_| "Unknown device".into());
            out.push(Device { default: id == default, id, name });
        }
        Ok(out)
    }
}

/// Windows' own (undocumented, but the one the Sound settings use) way to change the default device.
#[allow(non_snake_case, dead_code)]
mod policy {
    use windows::core::{interface, IUnknown, IUnknown_Vtbl, HRESULT, PCWSTR};
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
pub unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, id: PCWSTR, f: *mut *mut core::ffi::c_void) -> HRESULT;
    fn GetDeviceFormat(&self, id: PCWSTR, d: i32, f: *mut *mut core::ffi::c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, id: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, id: PCWSTR, a: *mut core::ffi::c_void, b: *mut core::ffi::c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, id: PCWSTR, d: i32, a: *mut i64, b: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, id: PCWSTR, p: *mut i64) -> HRESULT;
    fn GetShareMode(&self, id: PCWSTR, m: *mut core::ffi::c_void) -> HRESULT;
    fn SetShareMode(&self, id: PCWSTR, m: *mut core::ffi::c_void) -> HRESULT;
    fn GetPropertyValue(&self, id: PCWSTR, k: *const core::ffi::c_void, v: *mut core::ffi::c_void) -> HRESULT;
    fn SetPropertyValue(&self, id: PCWSTR, k: *const core::ffi::c_void, v: *const core::ffi::c_void) -> HRESULT;
    pub fn SetDefaultEndpoint(&self, id: PCWSTR, role: u32) -> HRESULT;
    fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
}
}
use policy::IPolicyConfig;
const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Makes `id` (one of devices()) the default for sound, multimedia and calls.
pub fn set_default(id: &str) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let pc: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
        let w: Vec<u16> = id.encode_utf16().chain([0]).collect();
        for role in 0..3 {
            pc.SetDefaultEndpoint(PCWSTR(w.as_ptr()), role).ok()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    // reads this PC's devices; a PC with sound has at least one speaker, each with a name
    #[test]
    fn lists_devices() {
        let out = super::devices(false).unwrap();
        assert!(out.iter().all(|d| !d.id.is_empty() && !d.name.is_empty()));
        assert!(out.is_empty() || out.iter().filter(|d| d.default).count() == 1);
    }
}

/// my version: the default microphone muted or not (for Ctrl+Alt+M on the island).
pub fn mic_muted() -> windows::core::Result<bool> {
    endpoint(eCapture, |e| unsafe { Ok(e.GetMute()?.as_bool()) })
}

pub fn set_mic_mute(m: bool) -> windows::core::Result<()> {
    endpoint(eCapture, |e| unsafe { e.SetMute(m, &GUID::zeroed()) })
}

// my version: each app's own volume (Windows' Volume mixer), on the default speaker.
use windows::{
    core::Interface,
    Win32::{
        Media::Audio::{IAudioSessionControl2, IAudioSessionManager2, ISimpleAudioVolume},
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

/// One app playing sound now: its process, a name to show, its volume (0..1) and mute.
pub struct AppVolume {
    pub pid: u32,
    pub name: String,
    pub vol: f32,
    pub muted: bool,
}

fn exe_name(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        let stem = path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
        let mut c = stem.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }
}

fn each_session(mut f: impl FnMut(u32, &ISimpleAudioVolume)) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
        let list = mgr.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
            let pid = ctl2.GetProcessId().unwrap_or(0);
            if let Ok(v) = ctl.cast::<ISimpleAudioVolume>() {
                f(pid, &v);
            }
        }
        Ok(())
    }
}

/// The apps with a sound session now, one row per app (its first session), Windows' own sounds
/// left out (they have no app).
pub fn app_volumes() -> Vec<AppVolume> {
    let mut out: Vec<AppVolume> = Vec::new();
    let _ = each_session(|pid, v| unsafe {
        if pid == 0 || out.iter().any(|a| a.pid == pid) {
            return;
        }
        let name = exe_name(pid);
        if name.is_empty() {
            return;
        }
        out.push(AppVolume { pid, name, vol: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().map(|m| m.as_bool()).unwrap_or(false) });
    });
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Sets every sound session of the app `pid` to `vol` (0..1), unmuting it when above 0.
pub fn set_app_volume(pid: u32, vol: f32) {
    let vol = vol.clamp(0.0, 1.0);
    let _ = each_session(|p, v| unsafe {
        if p == pid {
            let _ = v.SetMasterVolume(vol, &GUID::zeroed());
            if vol > 0.0 {
                let _ = v.SetMute(false, &GUID::zeroed());
            }
        }
    });
}
