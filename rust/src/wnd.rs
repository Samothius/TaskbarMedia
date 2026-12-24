//! Window procedures and the low-level mouse hook.

use crate::app;
use crate::win::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetCapture, ReleaseCapture};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// WM_MOUSELEAVE lives in Win32::UI::Controls in windows-rs; without a real constant the
/// match arm would be parsed as a catch-all binding and swallow every message.
const WM_MOUSELEAVE: u32 = 0x02A3;

static mut HOOK: HHOOK = HHOOK(std::ptr::null_mut());
static mut KEY_HOOK: HHOOK = HHOOK(std::ptr::null_mut());

pub unsafe fn install_hook() {
    let hinst = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
    if HOOK.0.is_null() {
        HOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), Some(hinst), 0).unwrap_or_default();
    }
    if KEY_HOOK.0.is_null() {
        KEY_HOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook_proc), Some(hinst), 0).unwrap_or_default();
    }
}

unsafe extern "system" fn key_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Escape dismisses the flyout / menu; a low-level hook catches even a quick tap.
    if code >= 0 && crate::app_ready() && (wparam.0 as u32) == WM_KEYDOWN {
        // Low-level keyboard hook: lParam is a KBDLLHOOKSTRUCT pointer, not a WM_KEYDOWN lParam.
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.vkCode == VK_ESCAPE as u32 {
            let a = app();
            if a.popup_active() {
                a.hide_popups();
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(Some(KEY_HOOK), code, wparam, lparam)
}

pub unsafe fn remove_hook() {
    if !HOOK.0.is_null() {
        let _ = UnhookWindowsHookEx(HOOK);
        HOOK = HHOOK(std::ptr::null_mut());
    }
    if !KEY_HOOK.0.is_null() {
        let _ = UnhookWindowsHookEx(KEY_HOOK);
        KEY_HOOK = HHOOK(std::ptr::null_mut());
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && crate::app_ready() {
        let m = wparam.0 as u32;
        if m == WM_MOUSEWHEEL {
            // Wheel over the pill's volume button: nudge the volume of the media app (or the
            // master endpoint when no media session exists) by 5 % per notch.
            let info = hook_struct(lparam);
            let a = app();
            // Mixer open: wheel over the panel drives volume (master / per-app rows). Done in
            // the hook so it works even when the system does not route wheel input to
            // inactive windows.
            if a.flyout_visible && point_in(info.pt, a.mixer_rect()) {
                let delta = ((info.mouseData >> 16) & 0xFFFF) as i16 as i32;
                a.on_flyout_wheel(delta);
                return LRESULT(1);
            }
            if a.hover == 3 && a.visible && a.layout.has_volume {
                let b = a.layout.buttons[3];
                let s = crate::render::scale();
                let cx = ((info.pt.x - a.pos.0) as f32 / s).round() as i32;
                let cy = ((info.pt.y - a.pos.1) as f32 / s).round() as i32;
                if cx >= b.0 - 2 && cx < b.0 + b.2 + 2 && cy >= 0 && cy < crate::ui_pill::PILL_H {
                    let delta = ((info.mouseData >> 16) & 0xFFFF) as i16 as i32;
                    if delta != 0 {
                        let steps = delta as f32 / 120.0;
                        let cur = if a.audio.muted { 0.0 } else { a.audio.volume };
                        a.audio.set_volume(cur + steps * 0.05);
                        a.vol_flash_until = crate::now_ms() + 1300;
                        a.redraw();
                        return LRESULT(1);
                    }
                }
            }
        }
        if m == WM_LBUTTONDOWN || m == WM_RBUTTONDOWN {
            let info = hook_struct(lparam);
            let a = app();
            if a.popup_active() && crate::now_ms() - a.popup_opened_at > 250 {
                let inside = if a.flyout_visible {
                    let r = a.mixer_rect();
                    point_in(info.pt, r)
                } else {
                    let r = a.menu_rect();
                    point_in(info.pt, r)
                };
                // A click on the pill itself is handled by the pill (toggle / context menu).
                let pill = RECT {
                    left: a.pos.0,
                    top: a.pos.1,
                    right: a.pos.0 + a.canvas.w,
                    bottom: a.pos.1 + a.canvas.h,
                };
                if !inside && !point_in(info.pt, pill) {
                    let _ = PostMessageW(Some(a.hwnd), crate::WM_APP_HIDE_POPUP, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
    CallNextHookEx(Some(HOOK), code, wparam, lparam)
}

fn client_xy(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32)
}

/// Client pixels -> logical (96 dpi) units, which is what the hit tests work in.
fn logical_xy(lparam: LPARAM) -> (i32, i32) {
    let (x, y) = client_xy(lparam);
    let s = crate::render::scale();
    ((x as f32 / s).round() as i32, (y as f32 / s).round() as i32)
}

pub unsafe extern "system" fn pill_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if !crate::app_ready() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_TIMER {
        match wparam.0 {
            1 => app().tick_geometry(),
            2 => app().tick_media(),
            3 => app().tick_fast(),
            4 => app().tick_viz(),
            _ => {}
        }
        return LRESULT(0);
    }
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            // Per-pixel hit test against the canvas alpha: opaque pixels click the pill,
            // fully transparent ones (rounded corners) fall through to the taskbar.
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let r = window_rect(hwnd);
            let a = app();
            let cx = sx - r.left;
            let cy = sy - r.top;
            let alpha = if cx >= 0 && cy >= 0 && cx < a.canvas.w && cy < a.canvas.h {
                (a.canvas.px[(cy * a.canvas.w + cx) as usize] >> 24) & 0xFF
            } else {
                0
            };
            return LRESULT((if alpha > 8 { HTCLIENT as i32 } else { HTTRANSPARENT as i32 }) as isize);
        }
        WM_MOUSEMOVE => {
            let (x, y) = logical_xy(lparam);
            let down = (wparam.0 & 0x0001) != 0;
            app().on_pill_move(x, y, down);
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            app().on_pill_leave();
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = logical_xy(lparam);
            app().on_pill_down(x, y);
            let _ = SetCapture(hwnd);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (x, y) = logical_xy(lparam);
            let _ = ReleaseCapture();
            app().on_pill_up(x, y);
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            app().show_menu_at_cursor();
            return LRESULT(0);
        }
        m if m == crate::WM_APP_TRAY => {
            let mouse_msg = (lparam.0 as u32) & 0xFFFF;
            if mouse_msg == WM_LBUTTONUP || mouse_msg == WM_RBUTTONUP || mouse_msg == WM_LBUTTONDBLCLK {
                app().on_tray(mouse_msg);
            }
            return LRESULT(0);
        }
        m if m == crate::WM_APP_HIDE_POPUP => {
            app().hide_popups();
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub unsafe extern "system" fn flyout_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if !crate::app_ready() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
            let (x, y) = logical_xy(lparam);
            let down = (wparam.0 & 0x0001) != 0;
            app().on_flyout_move(x, y, down);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = logical_xy(lparam);
            let _ = SetCapture(hwnd);
            app().on_flyout_down(x, y);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            app().on_flyout_up();
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            app().on_flyout_leave();
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            app().on_flyout_wheel(delta);
            return LRESULT(0);
        }
        WM_RBUTTONDOWN => {
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub unsafe extern "system" fn menu_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if !crate::app_ready() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
            let (_, y) = logical_xy(lparam);
            app().on_menu_move(y);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            app().menu_down = true;
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (_, y) = logical_xy(lparam);
            app().on_menu_up(y);
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            app().on_menu_move(-1);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
