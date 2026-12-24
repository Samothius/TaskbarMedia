use serde::{Deserialize, Serialize};
use windows::core::PCWSTR;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    #[serde(rename = "ShowTitle", default = "default_true")]
    pub show_title: bool,
    #[serde(rename = "ShowVolume", default = "default_true")]
    pub show_volume: bool,
    #[serde(rename = "ShowViz", default = "default_true")]
    pub show_viz: bool,
    #[serde(rename = "HideWhenIdle", default)]
    pub hide_when_idle: bool,
    #[serde(rename = "GapFromTray", default = "default_gap")]
    pub gap_from_tray: i32,
    #[serde(rename = "OffsetPx", default)]
    pub offset_px: i32,
    /// Physical X of the monitor whose taskbar hosts the pill; i32::MIN = primary.
    #[serde(rename = "TargetMonitorLeft", default = "default_monitor")]
    pub target_monitor_left: i32,
    /// Device name of the monitor whose taskbar hosts the pill (`\\.\DISPLAY1`); empty = not set.
    #[serde(rename = "TargetMonitorDevice", default)]
    pub target_monitor_device: String,
    /// Core Audio endpoint id last selected in the mixer panel.
    #[serde(rename = "MixerDevice", default)]
    pub mixer_device: String,
    #[serde(rename = "EqBass", default)]
    pub eq_bass: f32,
    #[serde(rename = "EqMid", default)]
    pub eq_mid: f32,
    #[serde(rename = "EqTreble", default)]
    pub eq_treble: f32,
    /// Visualizer style index (0 bars, 1 dots, 2 mirror, 3 wave).
    #[serde(rename = "VizStyle", default)]
    pub viz_style: usize,
    /// Prefer a playing music app (Spotify, ...) over the system's current session, so music
    /// stays on the pill while a video plays in the background.
    #[serde(rename = "PreferMusicApps", default = "default_true")]
    pub prefer_music_apps: bool,
    /// Lowercase substrings matched against the session's app id (e.g. "spotify").
    #[serde(rename = "MusicApps", default = "default_music_apps")]
    pub music_apps: Vec<String>,
    /// Mixer panel background opacity in percent (100 = opaque).
    #[serde(rename = "MixerOpacity", default = "default_mixer_opacity")]
    pub mixer_opacity: i32,
}

fn default_mixer_opacity() -> i32 {
    100
}

/// Opacity steps cycled from the context menu.
pub const OPACITY_STEPS: [i32; 4] = [100, 90, 80, 70];

fn default_true() -> bool {
    true
}
fn default_music_apps() -> Vec<String> {
    DEFAULT_MUSIC_APPS.iter().map(|s| s.to_string()).collect()
}
pub const DEFAULT_MUSIC_APPS: &[&str] = &[
    "spotify",
    "applemusic",
    "zunemusic",
    "itunes",
    "musicbee",
    "foobar2000",
    "aimp",
    "winamp",
    "deezer",
    "tidal",
    "qobuz",
    "amazonmusic",
    "youtubemusic",
    "ytmusic",
    "soundcloud",
    "plexamp",
];
fn default_gap() -> i32 {
    8
}
fn default_monitor() -> i32 {
    i32::MIN
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_title: true,
            show_volume: true,
            show_viz: true,
            hide_when_idle: false,
            gap_from_tray: 8,
            offset_px: 0,
            target_monitor_left: i32::MIN,
            target_monitor_device: String::new(),
            mixer_device: String::new(),
            eq_bass: 0.0,
            eq_mid: 0.0,
            eq_treble: 0.0,
            viz_style: 0,
            prefer_music_apps: true,
            music_apps: default_music_apps(),
            mixer_opacity: 100,
        }
    }
}

fn dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("TaskbarMedia")
}

fn file() -> PathBuf {
    dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        match std::fs::read_to_string(file()) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(dir());
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(file(), text);
        }
    }
}

// ---- autostart (HKCU\...\Run) ---------------------------------------------

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "TaskbarMedia";
/// TaskId of the `windows.startupTask` extension in the MSIX manifest (AppxManifest.xml).
const STARTUP_TASK_ID: &str = "TaskbarMediaStartup";

/// True when the exe runs from an MSIX package (Microsoft Store build). In that case autostart
/// must go through the manifest's StartupTask instead of the registry Run key, which does not
/// survive package isolated storage.
pub fn is_packaged() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentPackageFullName(len: *mut u32, name: windows::core::PWSTR) -> i32;
    }
    unsafe {
        let mut len = 0u32;
        // Packaged: ERROR_INSUFFICIENT_BUFFER (122). Unpackaged: APPMODEL_ERROR_NO_PACKAGE (15700).
        GetCurrentPackageFullName(&mut len, windows::core::PWSTR::null()) != 15700
    }
}

fn startup_task() -> Option<windows::ApplicationModel::StartupTask> {
    use windows::core::HSTRING;
    unsafe {
        windows::ApplicationModel::StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))
            .ok()?
            .get()
            .ok()
    }
}

pub fn autostart_enabled() -> bool {
    if is_packaged() {
        use windows::ApplicationModel::StartupTaskState;
        return matches!(
            startup_task().and_then(|t| t.State().ok()),
            Some(StartupTaskState::Enabled) | Some(StartupTaskState::EnabledByPolicy)
        );
    }
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut key = HKEY::default();
        let sub = to_wide(RUN_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), Some(0), KEY_READ, &mut key).is_err() {
            return false;
        }
        let name = to_wide(VALUE_NAME);
        let mut ty = REG_VALUE_TYPE::default();
        let mut size: u32 = 0;
        let rc = RegQueryValueExW(key, PCWSTR(name.as_ptr()), None, Some(&mut ty), None, Some(&mut size));
        let _ = RegCloseKey(key);
        rc.is_ok() && size > 2
    }
}

pub fn set_autostart(enabled: bool) {
    if is_packaged() {
        if let Some(task) = startup_task() {
            unsafe {
                if enabled {
                    // May show the system consent prompt on some SKUs; enable is user-initiated here.
                    let _ = task.RequestEnableAsync().map(|op| op.get());
                } else {
                    let _ = task.Disable();
                }
            }
        }
        return;
    }
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut key = HKEY::default();
        let sub = to_wide(RUN_KEY);
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .is_err()
        {
            return;
        }
        let name = to_wide(VALUE_NAME);
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let quoted = format!("\"{}\"", exe.display());
                let w = to_wide(&quoted);
                let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
                let _ = RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(key, PCWSTR(name.as_ptr()));
        }
        let _ = RegCloseKey(key);
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn to_wide_n(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
