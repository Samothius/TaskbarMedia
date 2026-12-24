// Micro-benchmark for the mixer render path (dev tool).
#[path = "../render.rs"]
mod render;
#[path = "../icons.rs"]
mod icons;
#[path = "../ui_mixer.rs"]
mod ui_mixer;
#[path = "../ui_popup.rs"]
mod ui_popup;
#[path = "../config.rs"]
mod config;

use render::*;
use std::time::Instant;

fn main() {
    render::init_fonts();
    let apps = vec![
        ui_mixer::MixerAppView { name: "Spotify".into(), icon: None, volume: 0.62, muted: false },
        ui_mixer::MixerAppView { name: "Discord".into(), icon: None, volume: 0.45, muted: false },
        ui_mixer::MixerAppView { name: "Microsoft Edge".into(), icon: None, volume: 1.0, muted: false },
        ui_mixer::MixerAppView { name: "Steam".into(), icon: None, volume: 0.58, muted: false },
        ui_mixer::MixerAppView { name: "VLC media player".into(), icon: None, volume: 0.80, muted: false },
        ui_mixer::MixerAppView { name: "System Sounds".into(), icon: None, volume: 0.0, muted: true },
    ];
    let view = ui_mixer::MixerView {
        device_name: "Truthear Gate".into(),
        is_default: true,
        device_idx: 1,
        device_count: 2,
        master_volume: 0.62,
        master_muted: false,
        apps,
        eq_available: true,
        eq: [4.5, 0.0, -3.0],
        scroll: 0,
        opacity: 0.86,
    };
    for ss in [1i32, 2, 3] {
        set_scale(ss as f32);
        let t0 = Instant::now();
        let (c, _) = ui_mixer::render_mixer(&view, Some(ui_mixer::Hit::AppMute(1)), None, 0.86);
        let r = t0.elapsed();
        // warm: no hover, different opacity (bg rescale path)
        let t2 = Instant::now();
        let _ = ui_mixer::render_mixer(&view, None, None, 0.72);
        let r2 = t2.elapsed();
        // warm again, same state (fully cached)
        let t3 = Instant::now();
        let _ = ui_mixer::render_mixer(&view, None, None, 0.72);
        let r3 = t3.elapsed();
        println!("scale={} out={}x{} cold={:?} warm(opacity change)={:?} warm(same)={:?}", ss, c.w, c.h, r, r2, r3);
        // The panel must come back at PANEL_W logical px scaled by the render scale / SS.
        let expect_w = ui_mixer::PANEL_W * ss / ui_mixer::SS;
        assert_eq!(c.w, expect_w, "panel width at scale {} (got {}, want {})", ss, c.w, expect_w);
        set_scale(1.0);
    }
    // --- component costs at 3x ---
    set_scale(3.0);
    let t = Instant::now();
    for _ in 0..40 {
        let _ = text_mask("Microsoft Edge", FONT_UI, 12.0, false);
    }
    println!("40 text_mask(12px) @3x: {:?}", t.elapsed());
    let t = Instant::now();
    let mut c = Canvas::new(352, 439);
    let bg = Instant::now();
    c.fill_round_rect(0.5, 0.5, 351.5, 438.5, 8.5, Col::argb(220, 58, 62, 66));
    println!("canvas new {:?} big round rect {:?}", t.elapsed() - bg.elapsed(), bg.elapsed());
    let t = Instant::now();
    let m = text_mask("Microsoft Edge", FONT_UI, 12.0, false);
    for _ in 0..20 { c.draw_mask(&m, 32, 100, Col::rgb(240, 240, 240)); }
    println!("20 draw_mask: {:?}", t.elapsed());
    set_scale(1.0);
}
