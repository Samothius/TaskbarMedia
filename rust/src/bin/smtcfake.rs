//! Dev fixture: publishes a fake SMTC session (no audio at all) so the pill's session selection
//! can be verified end-to-end without touching real players.
//! usage: smtcfake "<title>" "<artist>" <seconds> [paused]
//! The session's app id is this exe's file name — copy the exe to e.g. `Spotify.exe` to act as a
//! music app.

use windows::core::{HSTRING, PCWSTR};
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::{ISystemMediaTransportControlsInterop, RoGetActivationFactory};
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn main() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let args: Vec<String> = std::env::args().skip(1).collect();
        let title = args.first().cloned().unwrap_or_else(|| "Fake Title".into());
        let artist = args.get(1).cloned().unwrap_or_else(|| "Fake Artist".into());
        let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(15);
        let paused = args.get(3).map(|s| s == "paused").unwrap_or(false);

        let hinst = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
        let cls = HSTRING::from("TbmFakeSmtc");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls.as_ptr()),
            PCWSTR(cls.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            200,
            100,
            None,
            None,
            Some(hinst),
            None,
        ) else {
            eprintln!("window failed");
            return;
        };

        let interop: ISystemMediaTransportControlsInterop =
            match RoGetActivationFactory(&HSTRING::from("Windows.Media.SystemMediaTransportControls")) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("interop factory failed: {e}");
                    return;
                }
            };
        let smtc: SystemMediaTransportControls = match interop.GetForWindow(hwnd) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("GetForWindow failed: {e}");
                return;
            }
        };
        let _ = smtc.SetIsEnabled(true);
        let _ = smtc.SetIsPlayEnabled(true);
        let _ = smtc.SetIsPauseEnabled(true);
        if let Ok(up) = smtc.DisplayUpdater() {
            let _ = up.SetType(MediaPlaybackType::Music);
            if let Ok(mp) = up.MusicProperties() {
                let _ = mp.SetTitle(&HSTRING::from(title.as_str()));
                let _ = mp.SetArtist(&HSTRING::from(artist.as_str()));
            }
            let _ = up.Update();
        }
        let status = if paused { MediaPlaybackStatus::Paused } else { MediaPlaybackStatus::Playing };
        let _ = smtc.SetPlaybackStatus(status);
        eprintln!("fake session: {:?} / {:?} status={:?} for {}s", title, artist, status, secs);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        let mut msg = MSG::default();
        while std::time::Instant::now() < deadline {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = DestroyWindow(hwnd);
    }
}
