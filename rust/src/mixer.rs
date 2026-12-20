//! Per-device audio mixer: output devices, master + per-app volumes, default-device switch.
//! Everything talks to Core Audio (IMMDeviceEnumerator / IAudioSessionManager2 / IPolicyConfig).

use crate::render::ImageRgba;
use crate::win::process_path;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::{Interface, BOOL, GUID, HRESULT, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct MixerApp {
    pub key: String,
    pub name: String,
    pub exe: String,
    pub icon: Option<ImageRgba>,
    pub volume: f32,
    pub muted: bool,
    pub active: bool,
    vol: Option<ISimpleAudioVolume>,
}

pub struct MixerDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub volume: f32,
    pub muted: bool,
    pub apps: Vec<MixerApp>,
    ep: Option<IAudioEndpointVolume>,
}

pub struct Mixer {
    pub devices: Vec<MixerDevice>,
    pub selected: usize,
    pub available: bool,
}

impl Mixer {
    pub fn new() -> Self {
        Self { devices: Vec::new(), selected: 0, available: false }
    }

    /// Re-enumerates output devices and their audio sessions, keeping `prefer` selected when present.
    pub fn reload(&mut self, prefer: &str) {
        self.devices.clear();
        unsafe {
            let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
                self.available = false;
                return;
            };
            let default_id = en
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()
                .and_then(|d| device_id(&d))
                .unwrap_or_default();
            let Ok(coll) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
                self.available = false;
                return;
            };
            let n = coll.GetCount().unwrap_or(0);
            for i in 0..n {
                let Ok(dev) = coll.Item(i) else { continue };
                let id = device_id(&dev).unwrap_or_default();
                let name = device_name(&dev);
                let ep: Option<IAudioEndpointVolume> = dev.Activate(CLSCTX_ALL, None).ok();
                let (volume, muted) = match &ep {
                    Some(e) => (
                        e.GetMasterVolumeLevelScalar().unwrap_or(1.0),
                        e.GetMute().unwrap_or(BOOL(0)).as_bool(),
                    ),
                    None => (1.0, false),
                };
                let apps = sessions(&dev);
                self.devices.push(MixerDevice {
                    is_default: !default_id.is_empty() && id == default_id,
                    id,
                    name,
                    volume,
                    muted,
                    apps,
                    ep,
                });
            }
        }
        self.available = !self.devices.is_empty();
        if self.devices.is_empty() {
            self.selected = 0;
            return;
        }
        let idx = self
            .devices
            .iter()
            .position(|d| !prefer.is_empty() && d.id == prefer)
            .or_else(|| self.devices.iter().position(|d| d.is_default))
            .unwrap_or(0);
        self.selected = idx.min(self.devices.len() - 1);
    }

    pub fn selected(&self) -> Option<&MixerDevice> {
        self.devices.get(self.selected)
    }

    pub fn selected_id(&self) -> String {
        self.selected().map(|d| d.id.clone()).unwrap_or_default()
    }

    pub fn cycle_device(&mut self, dir: i32) {
        if self.devices.is_empty() {
            return;
        }
        let n = self.devices.len() as i32;
        let cur = self.selected as i32;
        self.selected = (((cur + dir) % n + n) % n) as usize;
    }

    pub fn set_default_selected(&mut self, prefer: &str) -> bool {
        let Some(d) = self.selected() else { return false };
        let id = d.id.clone();
        let ok = unsafe { set_default_device(&id) };
        self.reload(if prefer.is_empty() { &id } else { prefer });
        ok
    }

    pub fn set_master_volume(&mut self, v: f32) {
        if v.is_nan() {
            return;
        }
        let v = v.clamp(0.0, 1.0);
        if let Some(d) = self.devices.get_mut(self.selected) {
            if let Some(ep) = &d.ep {
                unsafe {
                    if d.muted && v > 0.0 {
                        let _ = ep.SetMute(false, std::ptr::null());
                        d.muted = false;
                    }
                    let _ = ep.SetMasterVolumeLevelScalar(v, std::ptr::null());
                }
            }
            d.volume = v;
        }
    }

    pub fn set_master_muted(&mut self, muted: bool) {
        if let Some(d) = self.devices.get_mut(self.selected) {
            if let Some(ep) = &d.ep {
                unsafe {
                    let _ = ep.SetMute(muted, std::ptr::null());
                }
            }
            d.muted = muted;
        }
    }

    pub fn toggle_master_mute(&mut self) {
        let m = self.selected().map(|d| d.muted).unwrap_or(false);
        self.set_master_muted(!m);
    }

    pub fn set_app_volume(&mut self, app: usize, v: f32) {
        if v.is_nan() {
            return;
        }
        let v = v.clamp(0.0, 1.0);
        if let Some(d) = self.devices.get_mut(self.selected) {
            if let Some(a) = d.apps.get_mut(app) {
                if let Some(sv) = &a.vol {
                    unsafe {
                        if a.muted && v > 0.0 {
                            let _ = sv.SetMute(false, std::ptr::null());
                            a.muted = false;
                        }
                        let _ = sv.SetMasterVolume(v, std::ptr::null());
                    }
                }
                a.volume = v;
            }
        }
    }

    pub fn set_app_muted(&mut self, app: usize, muted: bool) {
        if let Some(d) = self.devices.get_mut(self.selected) {
            if let Some(a) = d.apps.get_mut(app) {
                if let Some(sv) = &a.vol {
                    unsafe {
                        let _ = sv.SetMute(muted, std::ptr::null());
                    }
                }
                a.muted = muted;
            }
        }
    }

    pub fn toggle_app_mute(&mut self, app: usize) {
        let m = self.selected().and_then(|d| d.apps.get(app)).map(|a| a.muted).unwrap_or(false);
        self.set_app_muted(app, !m);
    }
}

// ---- Core Audio helpers -----------------------------------------------------

unsafe fn device_id(dev: &IMMDevice) -> Option<String> {
    let p = dev.GetId().ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}

unsafe fn device_name(dev: &IMMDevice) -> String {
    let fallback = "Output device".to_string();
    let Ok(store) = dev.OpenPropertyStore(STGM_READ) else { return fallback };
    let Ok(mut pv) = store.GetValue(&PKEY_Device_FriendlyName) else { return fallback };
    let out = PropVariantToStringAlloc(&pv)
        .ok()
        .map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const c_void));
            s
        })
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback);
    let _ = PropVariantClear(&mut pv);
    out
}

unsafe fn sessions(dev: &IMMDevice) -> Vec<MixerApp> {
    let mut out: Vec<MixerApp> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return out };
    let Ok(list) = mgr.GetSessionEnumerator() else { return out };
    let n = list.GetCount().unwrap_or(0);
    for i in 0..n {
        let Ok(ctrl) = list.GetSession(i) else { continue };
        let Ok(sv) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
        let state = ctrl.GetState().unwrap_or(AudioSessionStateExpired);
        if state == AudioSessionStateExpired {
            continue;
        }
        let c2 = ctrl.cast::<IAudioSessionControl2>().ok();
        let pid = c2.as_ref().and_then(|c| c.GetProcessId().ok()).unwrap_or(0);
        let key = c2
            .as_ref()
            .and_then(|c| c.GetSessionInstanceIdentifier().ok())
            .map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const c_void));
                s
            })
            .unwrap_or_default();
        if pid == std::process::id() {
            // our own WASAPI loopback capture registers as a session - never list it
            continue;
        }
        let path = if pid == 0 { String::new() } else { process_path(pid) };
        if !path.is_empty() {
            if seen.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
                continue;
            }
            seen.push(path.clone());
        } else if out.iter().any(|a| a.name == "System Sounds") {
            continue;
        }
        let exe = path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_lowercase()
            .trim_end_matches(".exe")
            .to_string();
        let name = app_display_name(&path, &exe);
        let icon = if path.is_empty() { None } else { cached_icon(&path) };
        out.push(MixerApp {
            key,
            name,
            exe,
            icon,
            volume: sv.GetMasterVolume().unwrap_or(1.0),
            muted: sv.GetMute().unwrap_or(BOOL(0)).as_bool(),
            active: state == AudioSessionStateActive,
            vol: Some(sv),
        });
    }
    out.sort_by_key(|a| (a.name == "System Sounds", a.name.to_lowercase()));
    out
}

fn app_display_name(path: &str, exe: &str) -> String {
    if path.is_empty() {
        return "System Sounds".to_string();
    }
    if let Some(n) = name_cache_get(path) {
        return n;
    }
    let name = match exe {
        "spotify" => "Spotify".to_string(),
        "msedge" => "Microsoft Edge".to_string(),
        "chrome" => "Google Chrome".to_string(),
        "firefox" => "Firefox".to_string(),
        "brave" => "Brave".to_string(),
        "opera" | "opera_gx" => "Opera".to_string(),
        "steam" => "Steam".to_string(),
        "steamwebhelper" => "Steam Client".to_string(),
        "discord" => "Discord".to_string(),
        "telegram" => "Telegram".to_string(),
        "vlc" => "VLC".to_string(),
        "code" => "Visual Studio Code".to_string(),
        "explorer" => "Windows Explorer".to_string(),
        "applicationframehost" => "Windows App".to_string(),
        "music.ui" | "microsoft.media.player" => "Media Player".to_string(),
        "foobar2000" => "foobar2000".to_string(),
        "obs64" => "OBS Studio".to_string(),
        "ts3client_win64" => "TeamSpeak".to_string(),
        "taskbarmedia" => "Taskbar Media".to_string(),
        _ => {
            let mut s = exe.to_string();
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            s
        }
    };
    name_cache_put(path, &name);
    name
}

thread_local! {
    static NAME_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static ICON_CACHE: RefCell<HashMap<String, Option<ImageRgba>>> = RefCell::new(HashMap::new());
}

fn name_cache_get(path: &str) -> Option<String> {
    NAME_CACHE.with(|c| c.borrow().get(path).cloned())
}
fn name_cache_put(path: &str, name: &str) {
    NAME_CACHE.with(|c| c.borrow_mut().insert(path.to_string(), name.to_string()));
}

fn cached_icon(path: &str) -> Option<ImageRgba> {
    if let Some(v) = ICON_CACHE.with(|c| c.borrow().get(path).cloned()) {
        return v;
    }
    let v = unsafe { exe_icon(path) };
    ICON_CACHE.with(|c| c.borrow_mut().insert(path.to_string(), v.clone()));
    v
}

unsafe fn exe_icon(path: &str) -> Option<ImageRgba> {
    let w = crate::config::to_wide(path);
    let mut small = HICON::default();
    let n = ExtractIconExW(PCWSTR(w.as_ptr()), 0, None, Some(&mut small), 1);
    if n == 0 || n == u32::MAX || small.0.is_null() {
        return None;
    }
    let img = icon_to_rgba(small);
    let _ = DestroyIcon(small);
    img
}

unsafe fn icon_to_rgba(hicon: HICON) -> Option<ImageRgba> {
    let mut ii = ICONINFO::default();
    GetIconInfo(hicon, &mut ii).ok()?;
    let img = if !ii.hbmColor.0.is_null() { bitmap_to_rgba(ii.hbmColor) } else { None };
    if !ii.hbmColor.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
    }
    if !ii.hbmMask.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
    }
    img
}

unsafe fn bitmap_to_rgba(hbm: HBITMAP) -> Option<ImageRgba> {
    let mut bm = BITMAP::default();
    if GetObjectW(
        HGDIOBJ(hbm.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut BITMAP as *mut c_void),
    ) == 0
    {
        return None;
    }
    let w = bm.bmWidth;
    let h = bm.bmHeight.unsigned_abs() as i32;
    if w <= 0 || h <= 0 || w > 64 || h > 64 {
        return None;
    }
    let dc = CreateCompatibleDC(None);
    if dc.0.is_null() {
        return None;
    }
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u32; (w * h) as usize];
    let lines = GetDIBits(
        dc,
        hbm,
        0,
        h as u32,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(dc);
    if lines == 0 {
        return None;
    }
    let any_alpha = buf.iter().any(|p| (p >> 24) & 0xFF != 0);
    let mut px = Vec::with_capacity((w * h) as usize);
    for p in &buf {
        let b = (*p & 0xFF) as u8;
        let g = ((*p >> 8) & 0xFF) as u8;
        let r = ((*p >> 16) & 0xFF) as u8;
        let a = if any_alpha { ((*p >> 24) & 0xFF) as u8 } else { 255 };
        px.push([r, g, b, a]);
    }
    Some(ImageRgba { w, h, px })
}

// ---- default output device (undocumented IPolicyConfig) ----------------------

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

#[repr(C)]
struct PolicyVtable {
    _opaque: [usize; 0],
}

#[repr(transparent)]
#[derive(Clone)]
struct IPolicyConfig(windows::core::IUnknown);

unsafe impl Interface for IPolicyConfig {
    type Vtable = PolicyVtable;
    const IID: GUID = IID_IPOLICY_CONFIG;
}

/// Switches the system default output device for the console, multimedia and communications roles.
pub unsafe fn set_default_device(id: &str) -> bool {
    let Ok(pc) = CoCreateInstance::<_, IPolicyConfig>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) else {
        return false;
    };
    let raw = pc.0.as_raw();
    if raw.is_null() {
        return false;
    }
    let vtbl = *(raw as *const *const usize);
    // vtable: 0 QueryInterface, 1 AddRef, 2 Release, 3.. GetMixFormat, ... 13 SetDefaultEndpoint
    let set_default: extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT =
        std::mem::transmute(*vtbl.add(13));
    let w = crate::config::to_wide(id);
    let mut ok = true;
    for role in [0i32, 1, 2] {
        let hr = set_default(raw, PCWSTR(w.as_ptr()), role);
        if hr.is_err() {
            ok = false;
        }
    }
    // `pc` (an IUnknown) releases the COM object when it drops.
    ok
}
