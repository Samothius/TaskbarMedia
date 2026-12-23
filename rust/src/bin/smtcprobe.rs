//! Dev probe: dumps every SMTC session and what the pill would select.
//! usage: smtcprobe [--no-prefer] [music-app-token ...]

#[path = "../render.rs"]
mod render;
#[path = "../config.rs"]
mod config;
#[path = "../media.rs"]
mod media;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};

fn main() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "--check").unwrap_or(false) {
        let apps: Vec<String> = config::DEFAULT_MUSIC_APPS.iter().map(|s| s.to_string()).collect();
        let cases: [(&str, bool); 9] = [
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", true),
            ("Spotify.exe", true),
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", true),
            ("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", true),
            ("MSEdge", false),
            ("Chrome", false),
            ("msedge.exe", false),
            ("vlc.exe", false),
            ("", false),
        ];
        let mut ok = true;
        for (id, want) in cases {
            let got = media::is_music_app(id, &apps);
            println!("{:>5}  want={:<5} {:<58} {:?}", if got == want { "ok" } else { "FAIL" }, want, got, id);
            ok &= got == want;
        }
        println!("{}", if ok { "all match" } else { "MISMATCH" });
        return;
    }
    let prefer = !args.iter().any(|a| a == "--no-prefer");
    let tokens: Vec<String> = args.into_iter().filter(|a| a != "--no-prefer").collect();
    let tokens = if tokens.is_empty() {
        config::DEFAULT_MUSIC_APPS.iter().map(|s| s.to_string()).collect::<Vec<_>>()
    } else {
        tokens
    };

    println!("prefer_music={} tokens={:?}", prefer, tokens);
    match Manager::RequestAsync().ok().and_then(|o| o.get().ok()) {
        Some(m) => {
            let cur = m.GetCurrentSession().ok();
            let cur_id = cur.as_ref().map(|s| s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default());
            println!("current session app: {:?}", cur_id);
            match m.GetSessions() {
                Ok(v) => {
                    for s in &v {
                        let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
                        let status = s
                            .GetPlaybackInfo()
                            .ok()
                            .and_then(|i| i.PlaybackStatus().ok())
                            .map(|st| format!("{:?}", st))
                            .unwrap_or_else(|| "?".into());
                        let (title, artist) = match s.TryGetMediaPropertiesAsync().ok().and_then(|o| o.get().ok()) {
                            Some(p) => (
                                p.Title().map(|h| h.to_string()).unwrap_or_default(),
                                p.Artist().map(|h| h.to_string()).unwrap_or_default(),
                            ),
                            None => (String::new(), String::new()),
                        };
                        println!(
                            "  session app={:?} status={} is_current={} title={:?} artist={:?}",
                            app,
                            status,
                            cur_id.as_deref() == Some(app.as_str()),
                            title,
                            artist
                        );
                        let _ = PlaybackStatus::Playing;
                    }
                }
                Err(e) => println!("GetSessions failed: {e}"),
            }
        }
        None => println!("no SMTC manager"),
    }

    let mut media = media::Media::new();
    let changed = media.refresh(prefer, &tokens);
    println!(
        "PILL -> has_session={} playing={} app={:?} app_name={:?} title={:?} artist={:?} (changed={})",
        media.has_session,
        media.playing,
        media.source_app,
        media.app_name(),
        media.title,
        media.artist,
        changed
    );
}
