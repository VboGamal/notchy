//! The default speaker's volume and mute (Audio in NovaHelper.cs). The device is looked up on
//! every call, so switching to headphones is followed without any extra work.
use windows::{
    core::GUID,
    Win32::{
        Media::Audio::{eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        System::Com::{CoCreateInstance, CLSCTX_ALL},
    },
};

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        dev.Activate(CLSCTX_ALL, None)
    }
}

pub fn volume() -> windows::core::Result<f32> {
    unsafe { endpoint()?.GetMasterVolumeLevelScalar() }
}

pub fn muted() -> windows::core::Result<bool> {
    unsafe { Ok(endpoint()?.GetMute()?.as_bool()) }
}

pub fn set_volume(v: f32) -> windows::core::Result<()> {
    unsafe { endpoint()?.SetMasterVolumeLevelScalar(v, &GUID::zeroed()) }
}

pub fn set_mute(m: bool) -> windows::core::Result<()> {
    unsafe { endpoint()?.SetMute(m, &GUID::zeroed()) }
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
fn mic_endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        en.GetDefaultAudioEndpoint(eCapture, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

pub fn mic_muted() -> windows::core::Result<bool> {
    unsafe { Ok(mic_endpoint()?.GetMute()?.as_bool()) }
}

pub fn set_mic_mute(m: bool) -> windows::core::Result<()> {
    unsafe { mic_endpoint()?.SetMute(m, &GUID::zeroed()) }
}
