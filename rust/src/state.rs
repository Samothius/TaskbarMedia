//! Application state and geometry.

use crate::audio::Audio;
use crate::config::Settings;
use crate::eq::Eq;
use crate::media::Media;
use crate::mixer::Mixer;
use crate::render::*;
use crate::ui_mixer::{Hit, MixerLayout, MixerView};
use crate::ui_pill::*;
use crate::ui_popup::MenuRow;
use crate::viz::Viz;
use crate::win::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const PILL_H: i32 = 32;

pub struct App {
    pub hwnd: HWND,
    pub canvas: Canvas,
    /// Pill without the visualizer bars, re-blitted each animation frame.
    pub base: Canvas,
    pub pos: (i32, i32),
    pub layout: PillLayout,
    pub settings: Settings,
    pub media: Media,
    pub audio: Audio,
    pub viz: Viz,
    pub viz_retry: u32,
    pub hover: i32,
    pub dragging: bool,
    /// Body press seen; becomes a drag only after the pointer travels past the dead zone.
    pub drag_armed: bool,
    pub drag_start_cursor: i32,
    pub drag_start_cursor_y: i32,
    pub drag_start_left: i32,
    pub press_button: i32,
    pub fullscreen: bool,
    pub visible: bool,
    /// The docked spot is covered by the taskbar itself (Start open: the taskbar sits in the
    /// shell's z-order band, above any third-party topmost window), so the pill rides just
    /// above the bar until Start closes.
    pub lifted: bool,
    pub suppressed: bool,
    pub idle_hidden: bool,
    pub tick: u32,
    /// While now_ms() is below this the pill shows a temporary volume readout.
    pub vol_flash_until: i64,

    pub flyout: HWND,
    pub flyout_visible: bool,
    pub flyout_pos: (i32, i32),
    pub hover_mute: bool,

    pub mixer: Mixer,
    pub eq: Eq,
    pub mix_scroll: usize,
    pub mix_drag: Option<Hit>,
    pub mix_hover: Option<Hit>,
    pub mix_layout: Option<MixerLayout>,
    pub mix_view: Option<MixerView>,
    pub mix_sig: u64,

    pub menu: HWND,
    pub menu_visible: bool,
    pub menu_rows: Vec<MenuRow>,
    pub menu_spans: Vec<(i32, i32)>,
    pub menu_hover: i32,
    pub menu_pos: (i32, i32),
    pub menu_down: bool,
    /// Physical size of the rendered popups (for hit / outside-click rects).
    pub flyout_size: (i32, i32),
    pub menu_size: (i32, i32),
    /// DPI scale of the taskbar we are docked to.
    pub dpi_scale: f32,

    pub tray_icon: HICON,
    pub tray_added: bool,
    pub popup_opened_at: i64,
    pub left_was_down: bool,
    pub hook_on: bool,
    pub popup_is_flyout: bool,
}

impl App {
    pub fn new(hwnd: HWND) -> Self {
        let mut a = Self {
            hwnd,
            canvas: Canvas::new(10, PILL_H),
            base: Canvas::new(10, PILL_H),
            pos: (0, 0),
            layout: PillLayout { width: 10, buttons: [(0, 0, 0, 0); 4], has_art: false, has_title: false, has_volume: false, has_viz: false, viz_x: 0 },
            settings: Settings::load(),
            media: Media::new(),
            audio: Audio::new(),
            viz: Viz::new(),
            viz_retry: 0,
            hover: -1,
            dragging: false,
            drag_armed: false,
            drag_start_cursor: 0,
            drag_start_cursor_y: 0,
            drag_start_left: 0,
            press_button: -1,
            fullscreen: false,
            visible: false,
            lifted: false,
            suppressed: false,
            idle_hidden: false,
            tick: 0,
            vol_flash_until: 0,
            flyout: HWND::default(),
            flyout_visible: false,
            flyout_pos: (0, 0),
            hover_mute: false,
            mixer: Mixer::new(),
            eq: Eq::new(0.0, 0.0, 0.0),
            mix_scroll: 0,
            mix_drag: None,
            mix_hover: None,
            mix_layout: None,
            mix_view: None,
            mix_sig: 0,
            menu: HWND::default(),
            menu_visible: false,
            menu_rows: Vec::new(),
            menu_spans: Vec::new(),
            menu_hover: -1,
            menu_pos: (0, 0),
            menu_down: false,
            flyout_size: (0, 0),
            menu_size: (0, 0),
            dpi_scale: 1.0,
            tray_icon: HICON::default(),
            tray_added: false,
            popup_opened_at: 0,
            left_was_down: false,
            hook_on: false,
            popup_is_flyout: false,
        };
        a.eq = Eq::new(a.settings.eq_bass, a.settings.eq_mid, a.settings.eq_treble);
        a.mixer.reload(&a.settings.mixer_device);
        a.media.refresh(a.settings.prefer_music_apps, &a.settings.music_apps);
        let target = if a.media.has_session { a.media.app_name() } else { String::new() };
        a.audio.set_target(&target);
        // High-DPI: draw everything at the taskbar's monitor scale (logical layout -> physical).
        a.dpi_scale = dpi_scale_for_taskbar(a.active_bar().as_ref());
        set_scale(a.dpi_scale);
        a
    }

    pub fn init(&mut self) {
        self.flyout = create_layered("TaskbarMediaFlyout", crate::ui_mixer::PANEL_W, 200, -100, -100, true, Some(crate::wnd::flyout_wndproc)).unwrap_or_default();
        self.menu = create_layered("TaskbarMediaMenu", crate::ui_popup::MENU_W, 100, -100, -100, true, Some(crate::wnd::menu_wndproc)).unwrap_or_default();
        self.tray_icon = make_tray_icon();
    }

    pub fn pill_state(&self) -> PillState {
        let mut title = self.media.title.clone();
        let mut artist = self.media.artist.clone();
        if crate::now_ms() < self.vol_flash_until {
            // Temporary readout after changing the volume with the mouse wheel.
            title = if self.audio.muted {
                "Muted".to_string()
            } else {
                format!("Volume {}%", (self.audio.volume * 100.0).round() as i32)
            };
            artist = self.audio.target_label();
        }
        PillState {
            title,
            artist,
            playing: self.media.playing,
            art: self.media.art.clone(),
            show_title: self.settings.show_title,
            show_volume: self.settings.show_volume,
            show_viz: self.settings.show_viz && self.viz.avail,
            muted: self.audio.muted,
            volume: self.audio.volume,
            hover: self.hover,
            viz_style: self.settings.viz_style % crate::ui_pill::VIZ_STYLES,
        }
    }

    pub fn redraw(&mut self) {
        if !self.visible {
            return;
        }
        let (mut canvas, layout) = render_pill(&self.pill_state());
        self.layout = layout;
        // The cached base has no bars, so every animation frame starts from a clean slot.
        self.base = canvas.clone();
        draw_viz(&mut canvas, &self.layout, &self.viz.bars, self.settings.viz_style);
        self.canvas = canvas;
        self.place();
    }

    /// Presents the pill at its docked position (or just above the taskbar while lifted).
    pub fn place(&mut self) {
        let (x, y) = if self.lifted { self.lifted_position() } else { self.dock_position() };
        self.pos = (x, y);
        present(self.hwnd, &self.canvas, x, y);
    }

    /// Same x as the docked spot, sitting flush on the edge of the taskbar strip facing the
    /// desktop (rides above the bar while the shell's own z-band keeps the bar on top).
    pub fn lifted_position(&self) -> (i32, i32) {
        let (x, y) = self.dock_position();
        match self.active_bar() {
            Some(b) => {
                let horizontal = b.bar.right - b.bar.left >= b.bar.bottom - b.bar.top;
                if horizontal {
                    (x, (b.bar.top - self.canvas.h).max(b.monitor.top))
                } else {
                    ((b.bar.left - self.canvas.w).max(b.monitor.left), y)
                }
            }
            None => (x, y),
        }
    }

    pub fn dock_position(&self) -> (i32, i32) {
        let Some(bar) = self.active_bar() else { return self.pos };
        let tb = bar.bar;
        let tray = bar.tray;
        let w = self.canvas.w;
        let h = self.canvas.h;
        let gap = (self.settings.gap_from_tray as f32 * self.dpi_scale).round() as i32;
        if tb.right - tb.left >= tb.bottom - tb.top {
            let default_left = tray.left - gap - w;
            let min_left = tb.left + 4;
            let max_left = default_left.max(min_left);
            let left = (default_left + self.settings.offset_px).clamp(min_left, max_left);
            let top = tb.top + (tb.bottom - tb.top - h) / 2;
            (left, top)
        } else {
            let default_top = tray.top - gap - h;
            let min_top = tb.top + 4;
            let max_top = default_top.max(min_top);
            let top = (default_top + self.settings.offset_px).clamp(min_top, max_top);
            let left = tb.left + (tb.right - tb.left - w) / 2;
            (left, top)
        }
    }

    /// The taskbar on another monitor when a fullscreen app is filling the pill's monitor, so
    /// the pill stays reachable on the second screen instead of disappearing. Only used while
    /// fullscreen; the user's chosen monitor is never overwritten.
    pub fn alt_bar(&self) -> Option<Taskbar> {
        let cov = covered_monitor(self.hwnd)?;
        taskbars()
            .into_iter()
            .find(|b| b.monitor.left != cov.left || b.monitor.top != cov.top || b.monitor.right != cov.right || b.monitor.bottom != cov.bottom)
    }

    /// The taskbar the pill docks to right now: normally the user's chosen monitor; while a
    /// fullscreen app covers it, another monitor's taskbar if there is one (else `None`, hide).
    pub fn active_bar(&self) -> Option<Taskbar> {
        if self.fullscreen {
            return self.alt_bar();
        }
        self.pick_bar(None)
    }

    pub fn pick_bar(&self, cursor: Option<POINT>) -> Option<Taskbar> {
        let bars = taskbars();
        if bars.is_empty() {
            return None;
        }
        let pick = |i: usize| {
            let b = &bars[i];
            Taskbar { hwnd: b.hwnd, bar: b.bar, tray: b.tray, primary: b.primary, monitor: b.monitor, device: b.device.clone() }
        };
        if let Some(p) = cursor {
            for (i, b) in bars.iter().enumerate() {
                if point_in(p, b.monitor) {
                    return Some(pick(i));
                }
            }
            return None;
        }
        // The monitor the pill is docked to: matched by device name first (monitor coordinates
        // move when displays are rearranged), then by the legacy saved left edge.
        let dev = &self.settings.target_monitor_device;
        if !dev.is_empty() {
            if let Some(i) = bars.iter().position(|b| b.device.eq_ignore_ascii_case(dev)) {
                return Some(pick(i));
            }
            if monitors().iter().any(|(d, _)| d.eq_ignore_ascii_case(dev)) {
                // The monitor is still connected but its taskbar is not enumerable right now
                // (hidden by a fullscreen app, Explorer restarting, display waking up). Hold the
                // last position instead of appearing on another monitor's taskbar.
                return None;
            }
            // Monitor unplugged / disabled: fall through to the primary taskbar.
        } else if self.settings.target_monitor_left != i32::MIN {
            let left = self.settings.target_monitor_left;
            if let Some(i) = bars.iter().position(|b| b.monitor.left == left) {
                return Some(pick(i));
            }
            if monitors().iter().any(|(_, r)| r.left == left) {
                return None;
            }
        }
        for (i, b) in bars.iter().enumerate() {
            if b.primary {
                return Some(pick(i));
            }
        }
        // Never fall back to an arbitrary secondary taskbar: only an explicit drag docks there.
        None
    }
}
