#![windows_subsystem = "windows"]

mod audio;
mod config;
mod eq;
mod icons;
mod input;
mod media;
mod mixer;
mod popup;
mod render;
mod state;
mod tick;
mod ui_mixer;
mod ui_pill;
mod ui_popup;
mod viz;
mod win;
mod wnd;

use state::App;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_APP_HIDE_POPUP: u32 = WM_APP + 5;
pub const WM_APP_TRAY: u32 = WM_APP + 1;

static mut APP_PTR: *mut App = std::ptr::null_mut();

pub fn app_ready() -> bool {
    unsafe { !APP_PTR.is_null() }
}

pub fn app() -> &'static mut App {
    unsafe { &mut *APP_PTR }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        // single instance
        let _mutex = match CreateMutexW(None, false, windows::core::w!("TaskbarMedia.Rust.Single")) {
            Ok(m) => m,
            Err(_) => return,
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        render::init_fonts();
        let Some(hwnd) = win::create_layered("TaskbarMediaPill", 10, state::PILL_H, -100, -100, true, Some(wnd::pill_wndproc)) else {
            return;
        };

        let app_ptr = Box::into_raw(Box::new(App::new(hwnd)));
        APP_PTR = app_ptr;
        app().init();
        // Do not flash over a fullscreen game if the app starts while one is running.
        app().fullscreen = win::fullscreen_active(hwnd);
        if !app().fullscreen {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            app().visible = true;
            app().redraw();
        }
        app().tray_add();

        SetTimer(Some(hwnd), 1, 700, None);
        SetTimer(Some(hwnd), 2, 1000, None);
        SetTimer(Some(hwnd), 3, 90, None);
        SetTimer(Some(hwnd), 4, 33, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
