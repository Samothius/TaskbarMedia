//! Mixer panel and context menu windows: show, hide, render, input.

use crate::state::App;
use crate::ui_mixer::*;
use crate::ui_popup::*;
use crate::win::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

impl App {
    pub fn popup_active(&self) -> bool {
        self.flyout_visible || self.menu_visible
    }

    pub fn hide_popups(&mut self) {
        unsafe {
            let _ = ShowWindow(self.flyout, SW_HIDE);
            let _ = ShowWindow(self.menu, SW_HIDE);
        }
        self.flyout_visible = false;
        self.menu_visible = false;
        self.mix_drag = None;
        self.mix_hover = None;
        self.menu_hover = -1;
        self.menu_down = false;
        self.popup_opened_at = 0;
        self.remove_hook();
        if self.hover == 3 && self.visible {
            // keep the hook for the wheel-over-volume shortcut
            self.install_hook();
        }
    }

    pub fn install_hook(&mut self) {
        if self.hook_on {
            return;
        }
        self.hook_on = true;
        unsafe {
            crate::wnd::install_hook();
        }
    }

    pub fn remove_hook(&mut self) {
        if !self.hook_on {
            return;
        }
        self.hook_on = false;
        unsafe {
            crate::wnd::remove_hook();
        }
    }

    // ---- mixer panel --------------------------------------------------------

    pub fn build_view(&self) -> MixerView {
        let (device_name, is_default, master_volume, master_muted, apps) = match self.mixer.selected() {
            Some(d) => (
                d.name.clone(),
                d.is_default,
                d.volume,
                d.muted,
                d.apps
                    .iter()
                    .map(|a| MixerAppView { name: a.name.clone(), icon: a.icon.clone(), volume: a.volume, muted: a.muted })
                    .collect::<Vec<_>>(),
            ),
            None => ("No output device".to_string(), false, 0.0, false, Vec::new()),
        };
        MixerView {
            device_name,
            is_default,
            device_idx: self.mixer.selected,
            device_count: self.mixer.devices.len(),
            master_volume,
            master_muted,
            apps,
            eq_available: self.eq.available && !self.eq.failed,
            eq: self.eq.gains(),
            scroll: self.mix_scroll,
            opacity: self.settings.mixer_opacity.clamp(crate::ui_mixer::OP_MIN_PCT, 100) as f32 / 100.0,
        }
    }

    pub fn toggle_flyout(&mut self) {
        if self.flyout_visible {
            self.hide_popups();
        } else {
            self.show_flyout();
        }
    }

    pub fn show_flyout(&mut self) {
        if !self.settings.show_volume || self.flyout.0.is_null() {
            return;
        }
        self.mixer.reload(&self.settings.mixer_device);
        if self.mixer.selected().is_none() {
            return;
        }
        self.mix_scroll = 0;
        self.mix_drag = None;
        self.mix_hover = None;
        // Freeze the anchor at the click point: redraws while the panel is open (hover, audio
        // polling, slider drags) must not re-read the cursor or the panel follows the mouse.
        self.flyout_anchor = Some(cursor_pos());
        self.flyout_visible = true;
        self.menu_visible = false;
        self.popup_opened_at = crate::now_ms();
        self.redraw_mixer(true);
        unsafe {
            let _ = ShowWindow(self.flyout, SW_SHOWNOACTIVATE);
        }
        keep_topmost(self.flyout);
        self.install_hook();
    }

    pub fn redraw_mixer(&mut self, force: bool) {
        let t0 = std::time::Instant::now();
        let (view, c, l) = {
            let view = self.build_view();
            let sig = view_signature(&view, self.mix_scroll);
            if !force && sig == self.mix_sig && self.mix_layout.is_some() {
                return;
            }
            let op = self.settings.mixer_opacity.clamp(crate::ui_mixer::OP_MIN_PCT, 100) as f32 / 100.0;
            // Supersample the panel 3x and box-downsample: GDI text, 1 px separators, slider
            // tracks and pixel icons come out smooth instead of stair-stepped / hinting-rough.
            // render_mixer does the supersample + downsample itself (SS in ui_mixer).
            let real = crate::render::scale();
            let ss = crate::ui_mixer::SS as f32;
            crate::render::set_scale(real * ss);
            let (c, l) = render_mixer(&view, self.mix_hover, self.mix_drag, op);
            crate::render::set_scale(real);
            (view, c, l)
        };
        let sig = view_signature(&view, self.mix_scroll);
        // Anchor: the point the panel was opened at (tray icon / pill speaker button), frozen
        // while the panel stays open so hover and slider moves do not drag it along.
        let cpos = self.flyout_anchor.unwrap_or_else(cursor_pos);
        let bar = self.pick_bar(Some(cpos)).or_else(|| self.active_bar());
        let mon = bar
            .as_ref()
            .map(|b| b.monitor)
            .or_else(|| monitors().into_iter().next().map(|(_, r)| r))
            .unwrap_or(RECT { left: 0, top: 0, right: 0, bottom: 0 });
        let bar_top = bar.as_ref().map(|b| b.bar.top).unwrap_or(mon.bottom);
        let center = cpos.x;
        let x = (center - c.w / 2).clamp(mon.left + 4, (mon.right - c.w - 4).max(mon.left + 4));
        let gap = (8.0 * c.s).round() as i32;
        let mut y = bar_top - c.h - gap;
        if y < mon.top + 4 {
            y = bar_top + gap;
        }
        self.flyout_pos = (x, y);
        self.flyout_size = (c.w, c.h);
        present(self.flyout, &c, x, y);
        self.mix_layout = Some(l);
        self.mix_view = Some(view);
        self.mix_sig = sig;
        if std::env::var_os("TBM_DIAG").is_some() {
            crate::win::diag(&format!(
                "mix redraw {:.1} ms {}x{}",
                t0.elapsed().as_secs_f64() * 1000.0,
                c.w,
                c.h
            ));
        }
    }

    pub fn mixer_rect(&self) -> RECT {
        RECT {
            left: self.flyout_pos.0,
            top: self.flyout_pos.1,
            right: self.flyout_pos.0 + self.flyout_size.0,
            bottom: self.flyout_pos.1 + self.flyout_size.1,
        }
    }

    fn mixer_hit(&self, x: i32, y: i32) -> Option<Hit> {
        match (&self.mix_layout, &self.mix_view) {
            (Some(l), Some(v)) => hit_test(l, v, x, y),
            _ => None,
        }
    }

    pub fn on_flyout_down(&mut self, x: i32, y: i32) {
        let hit = self.mixer_hit(x, y);
        match hit {
            Some(Hit::Prev) | Some(Hit::Next) | Some(Hit::Cycle) => {
                let dir = if hit == Some(Hit::Prev) { -1 } else { 1 };
                self.mixer.cycle_device(dir);
                self.mix_scroll = 0;
                self.settings.mixer_device = self.mixer.selected_id();
                self.settings.save();
                self.redraw_mixer(true);
            }
            Some(Hit::Default) => {
                let prefer = self.mixer.selected_id();
                let _ = self.mixer.set_default_selected(&prefer);
                self.redraw_mixer(true);
            }
            Some(Hit::MasterMute) => {
                self.mixer.toggle_master_mute();
                self.redraw_mixer(true);
            }
            Some(Hit::MasterTrack) => {
                self.mix_drag = Some(Hit::MasterTrack);
                self.drag_master(x);
            }
            Some(Hit::AppTrack(i)) => {
                self.mix_drag = Some(Hit::AppTrack(i));
                self.drag_app(i, x);
            }
            Some(Hit::AppMute(i)) => {
                self.mixer.toggle_app_mute(i);
                self.redraw_mixer(true);
            }
            Some(Hit::EqTrack(i)) => {
                self.mix_drag = Some(Hit::EqTrack(i));
                self.drag_eq(i, x);
            }
            Some(Hit::OpacityTrack) => {
                self.mix_drag = Some(Hit::OpacityTrack);
                self.drag_opacity(x);
            }
            Some(Hit::EqReset) => {
                self.eq.reset();
                self.eq.apply();
                self.save_eq();
                self.redraw_mixer(true);
            }
            None => {}
        }
    }

    pub fn on_flyout_move(&mut self, x: i32, y: i32, left_down: bool) {
        if let Some(d) = self.mix_drag {
            if left_down {
                match d {
                    Hit::MasterTrack => self.drag_master(x),
                    Hit::AppTrack(i) => self.drag_app(i, x),
                    Hit::EqTrack(i) => self.drag_eq(i, x),
                    Hit::OpacityTrack => self.drag_opacity(x),
                    _ => {}
                }
                return;
            }
            self.finish_mixer_drag();
        }
        let h = self.mixer_hit(x, y);
        if h != self.mix_hover {
            self.mix_hover = h;
            self.redraw_mixer(true);
        }
    }

    pub fn on_flyout_up(&mut self) {
        if self.mix_drag.is_some() {
            self.finish_mixer_drag();
        }
    }

    fn finish_mixer_drag(&mut self) {
        let d = self.mix_drag.take();
        if let Some(Hit::EqTrack(_)) = d {
            self.eq.apply();
            self.save_eq();
        }
        if self.mix_save_opacity {
            self.mix_save_opacity = false;
            self.settings.save();
        }
        self.mix_dirty = false;
        self.redraw_mixer(true);
    }

    pub fn on_flyout_leave(&mut self) {
        if self.mix_drag.is_some() {
            return;
        }
        if self.mix_hover.is_some() {
            self.mix_hover = None;
            self.redraw_mixer(true);
        }
    }

    pub fn on_flyout_wheel(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        let steps = delta as f32 / 120.0;
        const VOL_STEP: f32 = 0.02; // 2 % per notch
        let scale = crate::render::scale();
        let cpos = crate::win::cursor_pos();
        let y = ((cpos.y - self.flyout_pos.1) as f32 / scale).round() as i32;
        let (master_cy, master_vol, apps_y, shown): (i32, f32, i32, Vec<usize>) = match (&self.mix_layout, &self.mix_view) {
            (Some(l), Some(v)) => (
                l.master_track.2,
                v.master_volume,
                l.apps_y,
                l.shown.clone(),
            ),
            _ => return,
        };
        // Wheel over the opacity row: adjust panel opacity by 5 % per notch.
        if let Some(l) = self.mix_layout.as_ref() {
            let ocy = l.opacity_track.2;
            if (y - ocy).abs() <= 15 {
                let pct = (self.settings.mixer_opacity as f32 + steps * 5.0).round().clamp(crate::ui_mixer::OP_MIN_PCT as f32, 100.0) as i32;
                if pct != self.settings.mixer_opacity {
                    self.settings.mixer_opacity = pct;
                    self.settings.save();
                    self.redraw_mixer(false);
                }
                return;
            }
        }
        // Wheel over the master row: master volume. Over an app row: that app's volume.
        if (y - master_cy).abs() <= 15 {
            self.mixer.set_master_volume((master_vol + steps * VOL_STEP).clamp(0.0, 1.0));
            self.redraw_mixer(false);
            return;
        }
        for (row, app_idx) in shown.iter().enumerate() {
            let cy = apps_y + row as i32 * crate::ui_mixer::APP_ROW + crate::ui_mixer::APP_ROW / 2;
            if (y - cy).abs() <= crate::ui_mixer::APP_ROW / 2 {
                let cur = self
                    .mix_view
                    .as_ref()
                    .and_then(|v| v.apps.get(*app_idx))
                    .map(|a| a.volume)
                    .unwrap_or(0.0);
                self.mixer.set_app_volume(*app_idx, (cur + steps * VOL_STEP).clamp(0.0, 1.0));
                self.redraw_mixer(false);
                return;
            }
        }
        // Anywhere else: scroll the app list, as before.
        let view = self.build_view();
        let total = view.apps.len();
        if total <= MAX_APPS {
            return;
        }
        let max_scroll = total - MAX_APPS;
        let step = if delta > 0 { -1 } else { 1 };
        let next = (self.mix_scroll as i32 + step).clamp(0, max_scroll as i32) as usize;
        if next != self.mix_scroll {
            self.mix_scroll = next;
            self.redraw_mixer(true);
        }
    }

    /// Drag repaint pacing: render at most every ~30 ms and let the 30 fps tick pick up the
    /// rest. A full panel render is ~14 ms at 3x supersampling; doing that on every mouse move
    /// keeps the UI thread (and with it the low-level mouse hook) busy, which shows up as a
    /// laggy cursor while the mixer is open.
    fn drag_redraw(&mut self) {
        let now = crate::now_ms();
        if now.saturating_sub(self.mix_last_ms) >= 30 {
            self.mix_dirty = false;
            self.mix_last_ms = now;
            self.redraw_mixer(false);
        } else {
            self.mix_dirty = true;
        }
    }

    /// Called from the 30 fps tick: paints a pending drag frame.
    pub fn drain_mix(&mut self) {
        if self.mix_dirty && self.flyout_visible {
            let now = crate::now_ms();
            if now.saturating_sub(self.mix_last_ms) >= 30 {
                self.mix_dirty = false;
                self.mix_last_ms = now;
                self.redraw_mixer(false);
            }
        }
    }

    fn drag_master(&mut self, x: i32) {
        let Some(t) = self.mix_layout.as_ref().map(|l| l.master_track) else { return };
        let v = slider_frac(x, t.0, t.1);
        self.mixer.set_master_volume(v);
        self.drag_redraw();
    }

    fn drag_app(&mut self, i: usize, x: i32) {
        let Some(t) = self.mix_layout.as_ref().map(|l| l.app_track) else { return };
        let v = slider_frac(x, t.0, t.1);
        self.mixer.set_app_volume(i, v);
        self.drag_redraw();
    }

    fn drag_eq(&mut self, i: usize, x: i32) {
        let Some(t) = self.mix_layout.as_ref().and_then(|l| l.eq_tracks.get(i).copied()) else { return };
        let frac = slider_frac(x, t.0, t.1);
        let mut db = (frac * 24.0 - 12.0) * 2.0;
        db = db.round() / 2.0;
        if db.abs() < 0.6 {
            db = 0.0;
        }
        self.eq.set(i, db);
        self.drag_redraw();
    }

    /// Opacity slider: 40 % .. 100 % of the panel background.
    fn drag_opacity(&mut self, x: i32) {
        let Some(t) = self.mix_layout.as_ref().map(|l| l.opacity_track) else { return };
        let frac = slider_frac(x, t.0, t.1);
        let v = crate::ui_mixer::OP_MIN + frac * (1.0 - crate::ui_mixer::OP_MIN);
        let pct = (v * 100.0).round().clamp(crate::ui_mixer::OP_MIN_PCT as f32, 100.0) as i32;
        if pct != self.settings.mixer_opacity {
            self.settings.mixer_opacity = pct;
            self.mix_save_opacity = true;
            self.drag_redraw();
        }
    }

    fn save_eq(&mut self) {
        let g = self.eq.gains();
        self.settings.eq_bass = g[0];
        self.settings.eq_mid = g[1];
        self.settings.eq_treble = g[2];
        self.settings.save();
    }

    // ---- menu --------------------------------------------------------------

    pub fn show_menu_at_cursor(&mut self) {
        if self.menu.0.is_null() {
            return;
        }
        self.hide_flyout_only();
        self.menu_rows = menu_rows(&self.settings);
        self.menu_spans = menu_layout(&self.menu_rows).rows;
        self.menu_hover = -1;
        self.menu_down = false;
        self.menu_visible = true;
        self.popup_opened_at = crate::now_ms();

        let p = cursor_pos();
        let (c, layout) = render_menu(&self.menu_rows, -1);
        self.menu_spans = layout.rows;
        let bar = self.pick_bar(Some(p));
        let mon = bar
            .as_ref()
            .map(|b| b.monitor)
            .or_else(|| monitors().into_iter().next().map(|(_, r)| r))
            .unwrap_or(RECT { left: 0, top: 0, right: 0, bottom: 0 });
        let x = (p.x - 60).clamp(mon.left + 4, (mon.right - c.w - 4).max(mon.left + 4));
        let bar_top = bar.as_ref().map(|b| b.bar.top).unwrap_or(mon.bottom);
        let gap = (8.0 * c.s).round() as i32;
        let y = (bar_top - c.h - gap).max(mon.top + 4);
        self.menu_pos = (x, y);
        self.menu_size = (c.w, c.h);
        present(self.menu, &c, x, y);
        unsafe {
            let _ = ShowWindow(self.menu, SW_SHOWNOACTIVATE);
        }
        // A hidden topmost window can end up below normal windows when shown again, so the
        // menu must be re-asserted as topmost *after* ShowWindow.
        keep_topmost(self.menu);
        self.install_hook();
    }

    fn hide_flyout_only(&mut self) {
        if self.flyout_visible {
            unsafe {
                let _ = ShowWindow(self.flyout, SW_HIDE);
            }
            self.flyout_visible = false;
            self.mix_drag = None;
            self.mix_hover = None;
        }
    }

    pub fn redraw_menu(&mut self) {
        let (c, layout) = render_menu(&self.menu_rows, self.menu_hover);
        self.menu_spans = layout.rows;
        self.menu_size = (c.w, c.h);
        present(self.menu, &c, self.menu_pos.0, self.menu_pos.1);
    }

    pub fn menu_rect(&self) -> RECT {
        RECT {
            left: self.menu_pos.0,
            top: self.menu_pos.1,
            right: self.menu_pos.0 + self.menu_size.0,
            bottom: self.menu_pos.1 + self.menu_size.1,
        }
    }

    pub fn on_menu_move(&mut self, y: i32) {
        let mut hover = -1;
        for (i, (top, bottom)) in self.menu_spans.iter().enumerate() {
            if y >= *top && y < *bottom && !self.menu_rows[i].sep {
                hover = i as i32;
                break;
            }
        }
        if hover != self.menu_hover {
            self.menu_hover = hover;
            self.redraw_menu();
        }
    }

    pub fn on_menu_up(&mut self, y: i32) {
        // A click that did not start inside the menu must not activate a row: the click on the
        // tray icon (or the pill) can deliver its mouse-up to the freshly shown menu when it
        // appears under the cursor, which used to hit "Exit".
        if !self.menu_down {
            return;
        }
        self.menu_down = false;
        let mut idx = None;
        for (i, (top, bottom)) in self.menu_spans.iter().enumerate() {
            if y >= *top && y < *bottom && !self.menu_rows[i].sep {
                idx = Some(i);
                break;
            }
        }
        self.hide_popups();
        if let Some(i) = idx {
            crate::tick::menu_action(i);
        }
    }
}

pub fn slider_frac(x: i32, x0: i32, x1: i32) -> f32 {
    if x1 <= x0 {
        return 0.0;
    }
    ((x - x0) as f32 / (x1 - x0) as f32).clamp(0.0, 1.0)
}
