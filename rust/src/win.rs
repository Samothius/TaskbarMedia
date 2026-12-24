//! Win32 FFI helpers: layered window presentation, taskbar/tray geometry, fullscreen
//! detection, tray icon, low-level mouse hook, process names.

use crate::render::Canvas;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::core::BOOL;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Taskbar {
    pub hwnd: HWND,
    pub bar: RECT,
    pub tray: RECT,
    pub primary: bool,
    pub monitor: RECT,
    /// Stable monitor identity (`\\.\DISPLAY1`, ...). Monitor coordinates move when displays
    /// are rearranged, the device name does not.
    pub device: String,
}

/// Every active display: (device name, monitor rect).
pub fn monitors() -> Vec<(String, RECT)> {
    unsafe extern "system" fn cb(hmon: HMONITOR, _hdc: HDC, _rc: *mut RECT, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<(String, RECT)>);
        let mut mi = MONITORINFOEXW {
            monitorInfo: MONITORINFO { cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32, ..Default::default() },
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
            list.push((String::from_utf16_lossy(&mi.szDevice[..n]), mi.monitorInfo.rcMonitor));
        }
        BOOL(1)
    }
    let mut out: Vec<(String, RECT)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut out as *mut Vec<(String, RECT)> as isize));
    }
    out
}

/// Opt-in diagnostic trace (`TBM_DIAG=1`): appends one line per state change to
/// `%TEMP%\tbm-diag.log`. Never active in normal runs.
pub fn diag(line: &str) {
    if std::env::var_os("TBM_DIAG").is_none() {
        return;
    }
    use std::io::Write;
    let path = std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("tbm-diag.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", line);
    }
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn make_bar(hwnd: HWND, primary: bool) -> Option<Taskbar> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let mut bar = RECT::default();
        if GetWindowRect(hwnd, &mut bar).is_err() || bar.right <= bar.left || bar.bottom <= bar.top {
            return None;
        }
        let mut h_tray = FindWindowExW(Some(hwnd), None, w!("TrayNotifyWnd"), None).unwrap_or_default();
        if h_tray.0.is_null() {
            h_tray = FindWindowExW(Some(hwnd), None, w!("ClockButton"), None).unwrap_or_default();
        }
        if h_tray.0.is_null() {
            h_tray = FindWindowExW(Some(hwnd), None, w!("TopLevelWindowForOverflowXamlIsland"), None).unwrap_or_default();
        }
        let mut tray = RECT::default();
        let have = !h_tray.0.is_null()
            && GetWindowRect(h_tray, &mut tray).is_ok()
            && tray.right > tray.left
            && tray.bottom > tray.top;
        if !have {
            tray = bar;
            tray.left = bar.right - if primary { 320 } else { 72 };
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFOEXW {
            monitorInfo: MONITORINFO { cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32, ..Default::default() },
            ..Default::default()
        };
        let mut monitor = bar;
        let mut device = String::new();
        if GetMonitorInfoW(mon, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
            monitor = mi.monitorInfo.rcMonitor;
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
            device = String::from_utf16_lossy(&mi.szDevice[..n]);
        }
        Some(Taskbar { hwnd, bar, tray, primary, monitor, device })
    }
}

pub fn taskbars() -> Vec<Taskbar> {
    let mut out: Vec<Taskbar> = Vec::new();
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<Taskbar>);
        let cls = class_name(hwnd);
        let primary = cls == "Shell_TrayWnd";
        if primary || cls == "Shell_SecondaryTrayWnd" {
            if let Some(b) = make_bar(hwnd, primary) {
                list.push(b);
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut out as *mut Vec<Taskbar> as isize));
    }
    // Windows 10 hosts the Start menu inside the primary taskbar's window: while Start (or
    // Search) is open, explorer drops Shell_TrayWnd from top-level enumeration, so EnumWindows
    // does not yield it even though the bar is still there (visible, same rect, same tray).
    // FindWindowW keeps finding it by class — add it back so the pill stays docked and visible
    // while the Start menu is open instead of interpreting the bar as "not available".
    if !out.iter().any(|b| b.primary) {
        if let Ok(h) = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) } {
            if let Some(b) = make_bar(h, true) {
                out.push(b);
            }
        }
    }
    out
}

/// DPI scale (1.0 = 96 dpi) of the monitor a taskbar lives on.
pub fn dpi_scale_for_taskbar(bar: Option<&Taskbar>) -> f32 {
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    let dpi = match bar {
        Some(b) if !b.hwnd.0.is_null() => unsafe { GetDpiForWindow(b.hwnd) },
        _ => 0,
    };
    if dpi == 0 {
        1.0
    } else {
        (dpi as f32 / 96.0).clamp(1.0, 4.0)
    }
}

pub fn auto_hide() -> bool {
    unsafe {
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd);
        (state & ABS_AUTOHIDE as usize) != 0
    }
}

fn shell_pid() -> u32 {
    unsafe {
        let tb = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        let mut pid = 0u32;
        GetWindowThreadProcessId(tb, Some(&mut pid));
        pid
    }
}

fn covers_monitor(hwnd: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return false;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let scr = mi.rcMonitor;
        r.left <= scr.left && r.top <= scr.top && r.right >= scr.right && r.bottom >= scr.bottom
    }
}

/// Shell UI the user summoned on purpose: Start, Search, Task View, Action Center, the input
/// flyouts. They own no fullscreen app — pressing Win over a fullscreen game puts one of these
/// in the foreground while the game still fills the monitor behind it, so the fullscreen rule
/// must stand down and let the pill dock on the taskbar (which is where the user is looking).
fn shell_ui_foreground(fg: HWND, spid: u32) -> bool {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(fg, Some(&mut pid));
    }
    if pid == 0 || pid == spid {
        return true;
    }
    matches!(
        process_name(pid).as_str(),
        "startmenuexperiencehost"
            | "searchapp"
            | "searchhost"
            | "searchui"
            | "shellexperiencehost"
            | "sihost"
            | "textinputhost"
            | "lockapp"
    )
}

/// The monitor a fullscreen window is filling right now, if any (the foreground window or the
/// one burying the taskbar). Used to move the pill to another monitor's taskbar instead of
/// hiding it.
pub fn covered_monitor(own: HWND) -> Option<RECT> {
    unsafe {
        let mut own_pid = 0u32;
        GetWindowThreadProcessId(own, Some(&mut own_pid));
        let spid = shell_pid();
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == own || shell_ui_foreground(fg, spid) {
            return None;
        }
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut fg_pid));
        if fg_pid == own_pid || fg_pid == spid {
            return None;
        }
        let root = GetAncestor(fg, GA_ROOT);
        if !covers_monitor(root) {
            return None;
        }
        let mon = MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(mon, &mut mi).as_bool().then_some(mi.rcMonitor)
    }
}

/// The primary taskbar window (works even while Start has removed it from enumeration).
pub fn shell_tray_hwnd() -> HWND {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default() }
}

/// True while the user has Start / Search / shell flyouts open (the taskbar is then in the
/// shell's own z-order band, above every third-party topmost window).
pub fn shell_ui_open() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let spid = shell_pid();
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        pid == spid || shell_ui_foreground(fg, spid)
    }
}

pub fn fullscreen_active(own: HWND) -> bool {
    unsafe {
        let mut own_pid = 0u32;
        GetWindowThreadProcessId(own, Some(&mut own_pid));
        let spid = shell_pid();

        let fg = GetForegroundWindow();
        if !fg.0.is_null() && fg != own && shell_ui_foreground(fg, spid) {
            return false;
        }
        if !fg.0.is_null() && fg != own {
            let mut fg_pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut fg_pid));
            if fg_pid != own_pid && fg_pid != spid {
                let root = GetAncestor(fg, GA_ROOT);
                if covers_monitor(root) {
                    return true;
                }
            }
        }

        let h_bar = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        if !h_bar.0.is_null() {
            let mut tb = RECT::default();
            if GetWindowRect(h_bar, &mut tb).is_ok() {
                let midy = (tb.top + tb.bottom) / 2;
                let pts = [
                    POINT { x: (tb.left + tb.right) / 2, y: midy },
                    POINT { x: tb.right - 60, y: midy },
                    POINT { x: 60, y: midy },
                ];
                for pt in pts {
                    let under = WindowFromPoint(pt);
                    if under.0.is_null() {
                        continue;
                    }
                    let root = GetAncestor(under, GA_ROOT);
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(root, Some(&mut pid));
                    if root == h_bar || pid == spid || pid == own_pid {
                        continue;
                    }
                    if covers_monitor(root) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// One-line snapshot of everything the visibility decision depends on, for `TBM_DIAG`.
pub fn diag_state(own: HWND, fs: bool) -> String {
    unsafe {
        let fg = GetForegroundWindow();
        let mut fpid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut fpid));
        let mut r = RECT::default();
        let _ = GetWindowRect(fg, &mut r);
        let bar = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        let mut tb = RECT::default();
        let _ = GetWindowRect(bar, &mut tb);
        let mut enum_has = false;
        unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
            let hit = &mut *(lp.0 as *mut bool);
            if class_name(h) == "Shell_TrayWnd" {
                *hit = true;
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(cb), LPARAM(&mut enum_has as *mut bool as isize));
        let pr = window_rect(own);
        let cx = (pr.left + pr.right) / 2;
        let cy = (pr.top + pr.bottom) / 2;
        let under = GetAncestor(WindowFromPoint(POINT { x: cx, y: cy }), GA_ROOT);
        let mut upid = 0u32;
        GetWindowThreadProcessId(under, Some(&mut upid));
        let prev = GetWindow(own, GW_HWNDPREV).unwrap_or_default();
        // Walk the z-order upward from the pill: who is directly above it.
        let mut above = Vec::new();
        let mut h = prev;
        for _ in 0..4 {
            if h.0.is_null() {
                break;
            }
            let mut p = 0u32;
            GetWindowThreadProcessId(h, Some(&mut p));
            let root = GetAncestor(h, GA_ROOT);
            above.push(format!("{}:{}", class_name(root), process_name(p)));
            h = GetWindow(h, GW_HWNDPREV).unwrap_or_default();
        }
        let own_vis = IsWindowVisible(own).as_bool();
        format!(
            "fs={} vis={} ownVis={} lifted={} pos={},{} fg={}:{}({}) [{},{}-{},{}] tbVis={} tbEnum={} tb=[{},{}-{},{}] under={}:{} above=[{}]",
            fs,
            crate::app().visible,
            own_vis,
            crate::app().lifted,
            pr.left,
            pr.top,
            class_name(fg),
            process_name(fpid),
            fpid,
            r.left,
            r.top,
            r.right,
            r.bottom,
            IsWindowVisible(bar).as_bool(),
            enum_has,
            tb.left,
            tb.top,
            tb.right,
            tb.bottom,
            class_name(under),
            process_name(upid),
            above.join(", ")
        )
    }
}

/// Creates a transparent, non-activating, topmost layered popup window.
pub fn create_layered(class: &str, width: i32, height: i32, x: i32, y: i32, topmost: bool, wndproc: WNDPROC) -> Option<HWND> {
    unsafe {
        let hinst = HINSTANCE(GetModuleHandleW(None).ok()?.0);
        let cls_w = HSTRING::from(class);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wndproc,
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if topmost { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) };
        let hwnd = CreateWindowExW(
            ex,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(cls_w.as_ptr()),
            WS_POPUP,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(hinst),
            None,
        )
        .ok()?;
        Some(hwnd)
    }
}

/// Pushes a canvas to a layered window with per-pixel alpha.
pub fn present(hwnd: HWND, canvas: &Canvas, x: i32, y: i32) {
    unsafe {
        let screen_dc = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: canvas.w,
                biHeight: -canvas.h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        if let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            if !bits.is_null() {
                std::ptr::copy_nonoverlapping(canvas.px.as_ptr() as *const u8, bits as *mut u8, canvas.px.len() * 4);
            }
            let old = SelectObject(dc, bmp.into());
            let size = SIZE { cx: canvas.w, cy: canvas.h };
            let dst = POINT { x, y };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(hwnd, Some(screen_dc), Some(&dst), Some(&size), Some(dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen_dc);
    }
}

// ---- low level mouse hook --------------------------------------------------

pub const VK_LBUTTON: i32 = 0x01;
pub const VK_RBUTTON: i32 = 0x02;
pub const VK_ESCAPE: i32 = 0x1B;

pub fn install_mouse_hook(proc: HOOKPROC) -> isize {
    unsafe {
        match SetWindowsHookExW(WH_MOUSE_LL, proc, Some(HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0)), 0) {
            Ok(h) => h.0 as isize,
            Err(_) => 0,
        }
    }
}

pub fn remove_hook(h: HHOOK) {
    if !h.0.is_null() {
        unsafe {
            let _ = UnhookWindowsHookEx(h);
        }
    }
}

pub fn hook_struct(l: LPARAM) -> MSLLHOOKSTRUCT {
    unsafe { *(l.0 as *const MSLLHOOKSTRUCT) }
}

// ---- small helpers ---------------------------------------------------------

pub fn cursor_pos() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

pub fn key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) & 0x8000u16 as i16) != 0 }
}

pub fn point_in(p: POINT, r: RECT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

pub fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

pub fn process_path(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

pub fn process_name(pid: u32) -> String {
    let path = process_path(pid);
    let file = path.rsplit(['\\', '/']).next().unwrap_or("").to_string();
    file.strip_suffix(".exe").unwrap_or(&file).to_lowercase()
}

pub fn foreground_is_ours(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        let mut a = 0u32;
        let mut b = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut a));
        GetWindowThreadProcessId(own, Some(&mut b));
        a == b && a != 0
    }
}

pub fn keep_topmost(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}

/// Tray icon: the exe's own embedded icon (`app.ico`), so the tray always matches the app logo
/// and the current monitor's DPI (the shell small icon is exactly the tray size). Falls back to
/// the drawn play badge if the icon resource is missing.
pub fn make_tray_icon() -> HICON {
    unsafe {
        if let Ok(exe) = std::env::current_exe() {
            let path: Vec<u16> = exe.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
            let mut large = HICON::default();
            let mut small = HICON::default();
            let n = ExtractIconExW(PCWSTR(path.as_ptr()), 0, Some(&mut large), Some(&mut small), 1);
            if n > 0 {
                if !small.0.is_null() {
                    if !large.0.is_null() {
                        let _ = DestroyIcon(large);
                    }
                    return small;
                }
                if !large.0.is_null() {
                    return large;
                }
            }
        }
    }
    drawn_tray_icon()
}

/// Hand-drawn fallback: dark rounded square with a blue play triangle.
fn drawn_tray_icon() -> HICON {
    use crate::render::{Canvas, Col};
    let s = 32;
    // Pixel-exact 32x32 bitmap: drawn unscaled, Windows scales it for the tray itself.
    let mut c = Canvas::new_raw(s, s);
    c.fill_round_rect(1.0, 1.0, 31.0, 31.0, 7.0, Col::rgb(28, 29, 30));
    // border
    c.fill_round_rect(0.5, 0.5, 31.5, 31.5, 7.5, Col::argb(70, 255, 255, 255));
    c.fill_round_rect(1.5, 1.5, 30.5, 30.5, 6.5, Col::rgb(28, 29, 30));
    c.fill_triangle((11.0, 8.0), (24.0, 16.0), (11.0, 24.0), Col::rgb(76, 194, 255));

    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: s,
                biHeight: -s,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(_) => {
                ReleaseDC(None, dc);
                return HICON::default();
            }
        };
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(c.px.as_ptr() as *const u8, bits as *mut u8, c.px.len() * 4);
        }
        // monochrome mask (all opaque)
        let mask_dc = CreateCompatibleDC(Some(dc));
        let mask = CreateBitmap(s, s, 1, 1, None);
        let old = SelectObject(mask_dc, mask.into());
        let _ = PatBlt(mask_dc, 0, 0, s, s, BLACKNESS);
        SelectObject(mask_dc, old);
        let _ = DeleteDC(mask_dc);
        ReleaseDC(None, dc);

        let info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}
