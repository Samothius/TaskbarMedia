//! Per-app volume for the app that owns the current media session (Core Audio).
//! Falls back to the system master volume when no matching app session exists.

use crate::win::process_name;
use windows::core::Interface;
use windows::core::BOOL;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

pub struct Audio {
    device: Option<IMMDevice>,
    pub available: bool,
    pub using_app: bool,
    pub target_name: String,
    pub muted: bool,
    pub volume: f32,
    app_id: String,
    session_vol: Option<ISimpleAudioVolume>,
}

impl Audio {
    pub fn new() -> Self {
        let mut a = Self {
            device: None,
            available: false,
            using_app: false,
            target_name: String::new(),
            muted: false,
            volume: 1.0,
            app_id: String::new(),
            session_vol: None,
        };
        unsafe {
            if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    a.device = Some(dev);
                    a.available = true;
                }
            }
        }
        a.read();
        a
    }

    /// Tells the controller which app to follow (process name, e.g. "spotify"). Empty = master.
    pub fn set_target(&mut self, app: &str) {
        if app == self.app_id {
            return;
        }
        self.app_id = app.to_string();
        self.resolve();
        self.read();
    }

    fn resolve(&mut self) {
        self.session_vol = None;
        self.using_app = false;
        self.target_name.clear();
        let Some(dev) = &self.device else { return };
        let wanted = self.app_id.to_lowercase();
        if wanted.is_empty() {
            return;
        }
        unsafe {
            let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                return;
            };
            let Ok(list) = mgr.GetSessionEnumerator() else { return };
            let count = list.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else { continue };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                let pid = ctrl2.GetProcessId().unwrap_or(0);
                if pid == 0 {
                    continue;
                }
                let name = process_name(pid);
                if name.is_empty() {
                    continue;
                }
                if !app_matches(&wanted, &name) {
                    continue;
                }
                if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                    self.session_vol = Some(vol);
                    self.target_name = name;
                    self.using_app = true;
                    break;
                }
            }
        }
    }

    fn read(&mut self) {
        unsafe {
            if self.using_app {
                if let Some(v) = &self.session_vol {
                    self.muted = v.GetMute().unwrap_or(BOOL(0)).as_bool();
                    self.volume = v.GetMasterVolume().unwrap_or(1.0);
                    return;
                }
            }
            let Some(dev) = &self.device else { return };
            if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                self.muted = ep.GetMute().unwrap_or(BOOL(0)).as_bool();
                self.volume = ep.GetMasterVolumeLevelScalar().unwrap_or(1.0);
            }
        }
    }

    pub fn refresh(&mut self) {
        self.read();
    }

    pub fn set_volume(&mut self, scalar: f32) {
        let scalar = scalar.clamp(0.0, 1.0);
        unsafe {
            if self.using_app {
                if let Some(v) = &self.session_vol {
                    if self.muted && scalar > 0.0 {
                        let _ = v.SetMute(false, std::ptr::null());
                    }
                    let _ = v.SetMasterVolume(scalar, std::ptr::null());
                }
            } else if let Some(dev) = &self.device {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if self.muted && scalar > 0.0 {
                        let _ = ep.SetMute(false, std::ptr::null());
                    }
                    let _ = ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
                }
            }
        }
        self.read();
    }

    pub fn set_muted(&mut self, muted: bool) {
        unsafe {
            if self.using_app {
                if let Some(v) = &self.session_vol {
                    let _ = v.SetMute(muted, std::ptr::null());
                }
            } else if let Some(dev) = &self.device {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let _ = ep.SetMute(muted, std::ptr::null());
                }
            }
        }
        self.read();
    }

    pub fn toggle_mute(&mut self) {
        let m = self.muted;
        self.set_muted(!m);
    }

    pub fn target_label(&self) -> String {
        if self.using_app && !self.target_name.is_empty() {
            self.target_name.clone()
        } else {
            "System".to_string()
        }
    }
}

fn app_matches(wanted: &str, proc_name: &str) -> bool {
    if wanted.is_empty() || proc_name.is_empty() {
        return false;
    }
    if wanted == proc_name {
        return true;
    }
    if proc_name.len() >= 3 && wanted.contains(proc_name) {
        return true;
    }
    if wanted.len() >= 3 && proc_name.contains(wanted) {
        return true;
    }
    if (wanted == "msedge" || wanted == "microsoftedge") && proc_name.starts_with("msedge") {
        return true;
    }
    false
}
