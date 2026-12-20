//! Windows media session (SMTC): read now-playing state and send transport commands.

use crate::render::ImageRgba;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS};

pub struct Media {
    manager: Option<Manager>,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub has_session: bool,
    pub source_app: String,
    pub art: Option<ImageRgba>,
    art_key: String,
}

const VK_NEXT: u8 = 0xB0;
const VK_PREV: u8 = 0xB1;
const VK_PLAY: u8 = 0xB3;

impl Media {
    pub fn new() -> Self {
        Self {
            manager: None,
            title: String::new(),
            artist: String::new(),
            playing: false,
            has_session: false,
            source_app: String::new(),
            art: None,
            art_key: String::new(),
        }
    }

    fn ensure_manager(&mut self) -> bool {
        if self.manager.is_some() {
            return true;
        }
        match Manager::RequestAsync() {
            Ok(op) => match op.get() {
                Ok(m) => {
                    self.manager = Some(m);
                    true
                }
                Err(_) => false,
            },
            Err(_) => false,
        }
    }

    fn current(&self) -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
        let m = self.manager.as_ref()?;
        m.GetCurrentSession().ok()
    }

    /// Polls the active session. Returns true when the visible state changed.
    pub fn refresh(&mut self) -> bool {
        let before = (self.title.clone(), self.artist.clone(), self.playing, self.has_session, self.art_key.clone());
        if !self.ensure_manager() {
            return false;
        }
        let Some(session) = self.current() else {
            self.has_session = false;
            self.title.clear();
            self.artist.clear();
            self.playing = false;
            self.source_app.clear();
            self.art = None;
            self.art_key.clear();
            return before != (self.title.clone(), self.artist.clone(), self.playing, self.has_session, self.art_key.clone());
        };

        self.has_session = true;
        if let Ok(app) = session.SourceAppUserModelId() {
            self.source_app = app.to_string();
        }
        if let Ok(info) = session.GetPlaybackInfo() {
            if let Ok(status) = info.PlaybackStatus() {
                self.playing = status == PlaybackStatus::Playing;
            }
        }
        if let Ok(op) = session.TryGetMediaPropertiesAsync() {
            if let Ok(props) = op.get() {
                let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
                let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
                self.title = title;
                self.artist = artist;
                let key = format!("{}\u{1}{}", self.title, self.artist);
                if key != self.art_key || self.art.is_none() {
                    self.art_key = key;
                    self.art = props.Thumbnail().ok().and_then(|t| load_art(&t));
                }
            }
        }
        before != (self.title.clone(), self.artist.clone(), self.playing, self.has_session, self.art_key.clone())
    }

    pub fn toggle_play(&mut self) {
        if let Some(s) = self.current() {
            if let Ok(op) = s.TryTogglePlayPauseAsync() {
                if op.get().unwrap_or(false) {
                    return;
                }
            }
        }
        key(VK_PLAY);
    }

    pub fn next(&mut self) {
        if let Some(s) = self.current() {
            if let Ok(op) = s.TrySkipNextAsync() {
                if op.get().unwrap_or(false) {
                    return;
                }
            }
        }
        key(VK_NEXT);
    }

    pub fn previous(&mut self) {
        if let Some(s) = self.current() {
            if let Ok(op) = s.TrySkipPreviousAsync() {
                if op.get().unwrap_or(false) {
                    return;
                }
            }
        }
        key(VK_PREV);
    }

    /// The process name (lowercase, no .exe) that owns the current media session.
    pub fn app_name(&self) -> String {
        let raw = self.source_app.to_lowercase();
        let s = match raw.rfind('!') {
            Some(i) => raw[i + 1..].to_string(),
            None => raw,
        };
        let s = match s.rfind(['\\', '/']) {
            Some(i) => s[i + 1..].to_string(),
            None => s,
        };
        let s = s.strip_suffix(".exe").unwrap_or(&s).to_string();
        if s.starts_with("microsoft.") {
            if let Some(i) = s.rfind('.') {
                return s[i + 1..].to_string();
            }
        }
        s
    }
}

fn key(vk: u8) {
    unsafe {
        keybd_event(vk, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(vk, 0, windows::Win32::UI::Input::KeyboardAndMouse::KEYEVENTF_KEYUP, 0);
    }
}

fn load_art(t: &windows::Storage::Streams::IRandomAccessStreamReference) -> Option<ImageRgba> {
    let stream = t.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    let _ = reader.ReadBytes(&mut buf);
    let img = image::load_from_memory(&buf).ok()?;
    let rgba = img.to_rgba8();
    let small = image::imageops::resize(&rgba, 22, 22, image::imageops::FilterType::Triangle);
    let mut px = Vec::with_capacity(22 * 22);
    for p in small.pixels() {
        px.push([p[0], p[1], p[2], p[3]]);
    }
    Some(ImageRgba { w: 22, h: 22, px })
}
