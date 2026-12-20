//! Pill mouse input: hover, clicks, drag across taskbars, right-click menu.

use crate::state::App;
use crate::win::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

impl App {
    fn hit_button(&self, x: i32, y: i32) -> i32 {
        for (i, b) in self.layout.buttons.iter().enumerate() {
            if i == 3 && !self.layout.has_volume {
                continue;
            }
            if x >= b.0 && x < b.0 + b.2 && y >= b.1 && y < b.1 + b.3 {
                return i as i32;
            }
        }
        -1
    }

    /// The visualizer slot (with a small margin) is clickable: it cycles the style.
    fn viz_hit(&self, x: i32, y: i32) -> bool {
        self.layout.has_viz
            && x >= self.layout.viz_x - 3
            && x < self.layout.viz_x + crate::viz::VIZ_W + 3
            && y >= 2
            && y < crate::ui_pill::PILL_H - 2
    }

    /// Hit test including the visualizer (4).
    fn hit_target(&self, x: i32, y: i32) -> i32 {
        let b = self.hit_button(x, y);
        if b >= 0 {
            return b;
        }
        if self.viz_hit(x, y) {
            return 4;
        }
        -1
    }

    pub fn on_pill_down(&mut self, x: i32, y: i32) {
        if self.fullscreen {
            return;
        }
        let b = self.hit_target(x, y);
        if b >= 0 {
            self.press_button = b;
            self.hover = b;
            self.redraw();
            return;
        }
        let p = cursor_pos();
        self.dragging = true;
        self.drag_start_cursor = p.x;
        self.drag_start_left = self.pos.0;
    }

    pub fn on_pill_move(&mut self, x: i32, y: i32, left_down: bool) {
        unsafe {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
        }
        if self.dragging && left_down {
            self.do_drag();
            return;
        }
        if self.dragging {
            self.dragging = false;
        }
        let h = self.hit_target(x, y);
        if h != self.hover {
            self.hover = h;
            self.redraw();
        }
        // The wheel-volume shortcut needs the low-level mouse hook only while the cursor is
        // over the volume button; popups keep the same hook installed for Esc / outside clicks.
        if self.hover == 3 {
            self.install_hook();
        } else if !self.popup_active() && self.hook_on {
            self.remove_hook();
        }
    }

    fn do_drag(&mut self) {
        let p = cursor_pos();
        let Some(bar) = self.pick_bar(Some(p)) else { return };
        let tb = bar.bar;
        let tray = bar.tray;
        if tb.right - tb.left < tb.bottom - tb.top {
            return;
        }
        let w = self.canvas.w;
        let h = self.canvas.h;
        let gap = (self.settings.gap_from_tray as f32 * self.dpi_scale).round() as i32;
        let default_left = tray.left - gap - w;
        let min_left = tb.left + 4;
        let max_left = default_left.max(min_left);
        let new_left = (self.drag_start_left + (p.x - self.drag_start_cursor)).clamp(min_left, max_left);
        let top = tb.top + (tb.bottom - tb.top - h) / 2;
        self.pos = (new_left, top);
        self.settings.offset_px = new_left - default_left;
        self.settings.target_monitor_left = bar.monitor.left;
        present(self.hwnd, &self.canvas, new_left, top);
    }

    pub fn on_pill_up(&mut self, x: i32, y: i32) {
        let pressed = self.press_button;
        self.press_button = -1;
        if pressed >= 0 {
            let hit = self.hit_target(x, y);
            if hit == pressed {
                self.button_action(pressed);
            }
            self.hover = -1;
            self.redraw();
            return;
        }
        if self.dragging {
            self.dragging = false;
            self.settings.save();
            self.place();
        }
    }

    pub fn on_pill_leave(&mut self) {
        if self.hover != -1 && !self.dragging && self.press_button < 0 {
            self.hover = -1;
            self.redraw();
            if !self.popup_active() && self.hook_on {
                self.remove_hook();
            }
        }
    }

    fn button_action(&mut self, button: i32) {
        match button {
            0 => {
                self.media.previous();
                self.tick_media();
            }
            1 => {
                self.media.toggle_play();
                self.tick_media();
            }
            2 => {
                self.media.next();
                self.tick_media();
            }
            3 => {
                self.toggle_flyout();
            }
            4 => {
                // click on the visualizer: next style
                self.settings.viz_style = (self.settings.viz_style + 1) % crate::ui_pill::VIZ_STYLES;
                self.settings.save();
                self.redraw();
            }
            _ => {}
        }
    }

    /// Triggered by the media control messages coming from the tray icon.
    pub fn on_tray(&mut self, mouse_msg: u32) {
        match mouse_msg {
            WM_LBUTTONUP | WM_RBUTTONUP | WM_LBUTTONDBLCLK => {
                if self.popup_active() {
                    self.hide_popups();
                } else {
                    self.show_menu_at_cursor();
                }
            }
            _ => {}
        }
    }

    pub fn shutdown(&mut self) {
        self.hide_popups();
        self.tray_remove();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyWindow(self.flyout);
            let _ = DestroyWindow(self.menu);
            PostQuitMessage(0);
        }
    }
}
