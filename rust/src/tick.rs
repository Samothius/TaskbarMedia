//! Periodic work: docking/fullscreen, media poll, audio poll, tray.

use crate::state::{App, PILL_H};
use crate::win::*;
use crate::app;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

impl App {
    pub fn tick_geometry(&mut self) {
        let fs = fullscreen_active(self.hwnd);
        if fs != self.fullscreen {
            self.fullscreen = fs;
            if fs {
                self.hide_popups();
            }
            self.sync_visibility();
        }
        if !self.dragging {
            // The pill may have been dragged to a monitor with another scaling factor. When no
            // taskbar is resolvable (target taskbar hidden mid-transition) keep the current scale.
            if let Some(bar) = self.active_bar() {
                let want = dpi_scale_for_taskbar(Some(&bar));
                if (want - self.dpi_scale).abs() > 0.01 {
                    self.dpi_scale = want;
                    crate::render::set_scale(want);
                    self.hide_popups();
                    self.redraw();
                }
            }
        }
        if self.dragging {
            return;
        }
        self.sync_visibility();
    }

    /// Fast (90 ms) check so the pill reacts to a fullscreen app ending or the taskbar becoming
    /// usable again (alt-tab out of a game) within ~100 ms instead of waiting for the 700 ms
    /// docking tick. Costs one `fullscreen_active` probe; while the pill is visible and nothing
    /// changed it does nothing else.
    pub fn tick_fast(&mut self) {
        if self.dragging {
            return;
        }
        let fs = fullscreen_active(self.hwnd);
        self.diag_fast(fs);
        if fs != self.fullscreen {
            self.fullscreen = fs;
            if fs {
                self.hide_popups();
            }
            self.sync_visibility();
            return;
        }
        if fs {
            return;
        }
        if !self.visible {
            // Hidden without a fullscreen app in the way: the bar may just have come back
            // (game mode restore, Explorer redrawing the taskbar). Re-evaluate cheaply.
            self.sync_visibility();
        } else {
            self.zorder_guard();
        }
    }

    /// Keeps the pill on top of whatever is above it: re-raises over ordinary windows, and when
    /// the *taskbar itself* is on top (Start open: the taskbar moves into the shell's z-order
    /// band, which no third-party window can enter), rides just above the bar instead.
    fn zorder_guard(&mut self) {
        let cx = self.pos.0 + self.canvas.w / 2;
        let cy = self.pos.1 + self.canvas.h / 2;
        let under = unsafe { GetAncestor(WindowFromPoint(POINT { x: cx, y: cy }), GA_ROOT) };
        if under == self.hwnd {
            if self.lifted && !shell_ui_open() {
                self.lifted = false;
                self.place();
            }
            return;
        }
        let bar = shell_tray_hwnd();
        if !bar.0.is_null() && under == bar {
            if !self.lifted {
                self.lift_above_bar();
            }
            return;
        }
        let mut a = 0u32;
        let mut b = 0u32;
        unsafe {
            GetWindowThreadProcessId(under, Some(&mut a));
            GetWindowThreadProcessId(self.hwnd, Some(&mut b));
        }
        if a != b {
            keep_topmost(self.hwnd);
        }
    }

    /// Presents the pill directly above the taskbar strip (same x as its docked spot).
    fn lift_above_bar(&mut self) {
        self.lifted = true;
        let (x, ny) = self.lifted_position();
        if (x, ny) != self.pos {
            self.pos = (x, ny);
            present(self.hwnd, &self.canvas, x, ny);
        }
    }

    /// `TBM_DIAG` trace: log a line whenever the fast tick sees a different snapshot.
    fn diag_fast(&self, fs: bool) {
        use std::sync::Mutex;
        static LAST: Mutex<Option<String>> = Mutex::new(None);
        if std::env::var_os("TBM_DIAG").is_none() {
            return;
        }
        let s = diag_state(self.hwnd, fs);
        if let Ok(mut guard) = LAST.lock() {
            if guard.as_deref() != Some(s.as_str()) {
                *guard = Some(s.clone());
                diag(&format!("{} {}", crate::now_ms(), s));
            }
        }
    }

    /// Shows/hides the pill based on fullscreen, auto-hide taskbar, idle and the menu toggle.
    /// While a fullscreen app fills one monitor the pill moves to another monitor's taskbar if
    /// there is one; without a second monitor it hides and the tray icon is the way in.
    pub fn sync_visibility(&mut self) {
        let mut want = (!self.fullscreen || self.alt_bar().is_some())
            && !self.suppressed
            && !self.idle_hidden;
        if want {
            // No dockable taskbar right now (ours is hidden mid-transition, e.g. while a
            // fullscreen app restores the desktop): stay hidden instead of flashing up on
            // another monitor's taskbar. pick_bar never substitutes a secondary taskbar.
            let collapsed = auto_hide() && {
                match self.active_bar() {
                    Some(b) => {
                        let w = b.bar.right - b.bar.left;
                        let h = b.bar.bottom - b.bar.top;
                        (h < 12 && w > 12) || (w < 12 && h > 12)
                    }
                    None => false,
                }
            };
            if collapsed || self.active_bar().is_none() {
                want = false;
            }
        }
        if want && !self.visible {
            self.visible = true;
            self.lifted = false;
            let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            self.redraw();
            return;
        }
        if !want && self.visible {
            self.visible = false;
            self.lifted = false;
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            return;
        }
        if want && self.visible {
            // keep docked if the taskbar/tray edge moved (unless riding above the bar)
            if !self.lifted {
                let (x, y) = self.dock_position();
                if (x, y) != self.pos {
                    self.pos = (x, y);
                    present(self.hwnd, &self.canvas, x, y);
                }
            }
            // z-order guard: re-raise only when something covers the pill
            self.zorder_guard();
        }
    }

    pub fn tick_media(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let changed = self.media.refresh(self.settings.prefer_music_apps, &self.settings.music_apps);
        self.audio.set_target(&if self.media.has_session { self.media.app_name() } else { String::new() });
        let idle = self.settings.hide_when_idle && !self.media.has_session;
        let idle_changed = idle != self.idle_hidden;
        self.idle_hidden = idle;
        if idle_changed {
            self.sync_visibility();
        }
        let flash_expired = self.vol_flash_until != 0 && crate::now_ms() >= self.vol_flash_until;
        if flash_expired {
            self.vol_flash_until = 0;
        }
        if (changed || flash_expired) && self.visible {
            self.redraw();
        }
        if self.flyout_visible {
            self.audio.refresh();
            if self.mix_drag.is_none() {
                self.mixer.reload(&self.mixer.selected_id());
                self.redraw_mixer(false);
            }
        }
        self.refresh_tray_tip();
    }

    // ---- tray ---------------------------------------------------------------

    pub fn tray_add(&mut self) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: crate::WM_APP_TRAY,
            hIcon: self.tray_icon,
            ..Default::default()
        };
        let tip: Vec<u16> = "Taskbar Media".encode_utf16().collect();
        for (i, ch) in tip.iter().take(127).enumerate() {
            nid.szTip[i] = *ch;
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
        self.tray_added = true;
    }

    pub fn refresh_tray_tip(&mut self) {
        if !self.tray_added {
            return;
        }
        let mut text = if self.media.title.trim().is_empty() {
            "Taskbar Media".to_string()
        } else if self.media.artist.trim().is_empty() {
            self.media.title.clone()
        } else {
            format!("{} — {}", self.media.artist, self.media.title)
        };
        if text.chars().count() > 120 {
            text = text.chars().take(117).collect::<String>() + "...";
        }
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        for (i, ch) in text.encode_utf16().take(127).enumerate() {
            nid.szTip[i] = ch;
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn tray_remove(&mut self) {
        if !self.tray_added {
            return;
        }
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_added = false;
    }
}

/// Menu actions, keyed by row index in `menu_rows()`.
pub fn menu_action(index: usize) {
    let a = app();
    match index {
        0 => {
            a.settings.show_title = !a.settings.show_title;
            a.settings.save();
            a.redraw();
        }
        1 => {
            a.settings.show_volume = !a.settings.show_volume;
            a.settings.save();
            if !a.settings.show_volume && a.flyout_visible {
                a.hide_popups();
            }
            a.redraw();
        }
        2 => {
            a.settings.show_viz = !a.settings.show_viz;
            a.settings.save();
            a.redraw();
        }
        3 => {
            a.settings.hide_when_idle = !a.settings.hide_when_idle;
            a.settings.save();
            a.idle_hidden = a.settings.hide_when_idle && !a.media.has_session;
            a.sync_visibility();
        }
        4 => {
            a.settings.prefer_music_apps = !a.settings.prefer_music_apps;
            a.settings.save();
            a.tick_media();
        }
        5 => {
            crate::config::set_autostart(!crate::config::autostart_enabled());
        }
        7 => {
            a.settings.offset_px = 0;
            a.settings.target_monitor_left = i32::MIN;
            a.settings.target_monitor_device = String::new();
            a.settings.save();
            a.suppressed = false;
            a.sync_visibility();
            a.redraw();
        }
        8 => {
            a.suppressed = !a.suppressed;
            a.sync_visibility();
        }
        10 => {
            a.shutdown();
        }
        _ => {}
    }
    let _ = PILL_H;
}

impl App {
    /// 30 fps visualizer tick: pull loopback audio, recompute bars, blit the pill when they move.
    pub fn tick_viz(&mut self) {
        if !self.viz.avail {
            // capture failed (no device yet, exotic format): retry every few seconds
            if self.viz_retry == 0 {
                self.viz.retry();
                self.viz_retry = 90;
                if self.viz.avail {
                    self.redraw();
                }
            } else {
                self.viz_retry -= 1;
            }
            return;
        }
        if !self.visible || !self.settings.show_viz {
            // Hidden (fullscreen game, "Hide for now", ...): just drain the loopback so no
            // stale audio piles up, and let the bars fall without redrawing anything.
            self.viz.drain();
            let _ = self.viz.update(false);
            return;
        }
        let got = self.viz.pull();
        let moved = self.viz.update(got);
        if !moved {
            return;
        }
        self.canvas.px.copy_from_slice(&self.base.px);
        crate::ui_pill::draw_viz(&mut self.canvas, &self.layout, &self.viz.bars, self.settings.viz_style);
        // Present at the docked position directly: docking is re-resolved by the 700 ms
        // geometry tick, so no need to enumerate the taskbars 30 times a second.
        present(self.hwnd, &self.canvas, self.pos.0, self.pos.1);
    }
}
