// Offscreen preview of the pill, mixer panel and menu (scratch verification binary).
#[path = "../render.rs"]
mod render;
#[path = "../icons.rs"]
mod icons;
#[path = "../ui_pill.rs"]
mod ui_pill;
#[path = "../ui_mixer.rs"]
mod ui_mixer;
#[path = "../ui_popup.rs"]
mod ui_popup;
#[path = "../config.rs"]
mod config;

mod viz {
    pub const BARS: usize = 9;
    pub const BAR_W: i32 = 3;
    pub const BAR_GAP: i32 = 2;
    pub const VIZ_W: i32 = BARS as i32 * BAR_W + (BARS as i32 - 1) * BAR_GAP;
    pub const VIZ_H: i32 = 20;
}

use render::*;
use ui_pill::render_pill;

fn fake_art(c1: [u8; 3], c2: [u8; 3]) -> ImageRgba {
    let mut px = Vec::new();
    for y in 0..22 {
        for x in 0..22 {
            let t = (x + y) as f32 / 44.0;
            px.push([
                (c1[0] as f32 + (c2[0] as f32 - c1[0] as f32) * t) as u8,
                (c1[1] as f32 + (c2[1] as f32 - c1[1] as f32) * t) as u8,
                (c1[2] as f32 + (c2[2] as f32 - c1[2] as f32) * t) as u8,
                255,
            ]);
        }
    }
    ImageRgba { w: 22, h: 22, px }
}

/// Real app icon from a PNG file (TBM_ICON_DIR), resized to 16 px like the small HICONs the
/// mixer gets from ExtractIconEx in the real app. Used to composite store screenshots.
fn icon_png(name: &str) -> Option<ImageRgba> {
    let dir = std::env::var("TBM_ICON_DIR").ok()?;
    let img = image::open(format!("{}/{}.png", dir, name)).ok()?.to_rgba8();
    let small = image::imageops::resize(&img, 16, 16, image::imageops::FilterType::Lanczos3);
    let mut px = Vec::with_capacity(256);
    for p in small.pixels() {
        px.push([p[0], p[1], p[2], p[3]]);
    }
    Some(ImageRgba { w: 16, h: 16, px })
}

fn app_icon(c: [u8; 3]) -> ImageRgba {
    let mut px = Vec::new();
    for y in 0..16 {
        for x in 0..16 {
            px.push([c[0], c[1], c[2], 255]);
        }
    }
    ImageRgba { w: 16, h: 16, px }
}

fn blit(dst: &mut Canvas, src: &Canvas, x: i32, y: i32) {
    for sy in 0..src.h {
        for sx in 0..src.w {
            let p = src.px[(sy * src.w + sx) as usize];
            let a = ((p >> 24) & 0xFF) as f32 / 255.0;
            if a <= 0.0 {
                continue;
            }
            // premultiplied src over dst
            let dx = x + sx;
            let dy = y + sy;
            if dx < 0 || dy < 0 || dx >= dst.w || dy >= dst.h {
                continue;
            }
            let i = (dy * dst.w + dx) as usize;
            let d = dst.px[i];
            let dr = (d >> 16) & 0xFF;
            let dg = (d >> 8) & 0xFF;
            let db = d & 0xFF;
            let sr = (p >> 16) & 0xFF;
            let sg = (p >> 8) & 0xFF;
            let sb = p & 0xFF;
            let r = (sr as f32 + dr as f32 * (1.0 - a)).min(255.0) as u32;
            let g = (sg as f32 + dg as f32 * (1.0 - a)).min(255.0) as u32;
            let b = (sb as f32 + db as f32 * (1.0 - a)).min(255.0) as u32;
            dst.px[i] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }
}

fn main() {
    if let Ok(v) = std::env::var("TBM_SCALE") {
        if let Ok(f) = v.parse::<f32>() {
            set_scale(f);
        }
    }
    init_fonts();
    let out = std::env::args().nth(1).unwrap_or_else(|| "preview.png".into());

    // ---- pills ----
    let mut p1 = ui_pill::PillState {
        title: "Legion Inoculant".into(),
        artist: "TOOL".into(),
        playing: true,
        art: Some(fake_art([60, 40, 120], [20, 90, 160])),
        show_title: true,
        show_volume: true,
        show_viz: true,
        muted: false,
        volume: 0.75,
        hover: 1,
        viz_style: 0,
    };
    let mut p2 = ui_pill::PillState {
        title: "A Very Long Track Title That Keeps Going And Going Forever".into(),
        artist: "Some Artist With A Long Name".into(),
        playing: false,
        art: Some(fake_art([30, 90, 70], [140, 120, 40])),
        show_title: true,
        show_volume: true,
        show_viz: true,
        muted: false,
        volume: 0.4,
        hover: -1,
        viz_style: 1,
    };

    let bars = [0.22f32, 0.52, 0.88, 0.66, 0.44, 0.30, 0.58, 0.40, 0.22];
    let (mut pill1, l1) = render_pill(&p1);
    ui_pill::draw_viz(&mut pill1, &l1, &bars, 0);
    let (mut pill2, l2) = render_pill(&p2);
    ui_pill::draw_viz(&mut pill2, &l2, &bars, 1);

    let mut p3 = p2.clone_state();
    p3.show_title = true;
    let (mut pill3, l3) = render_pill(&p3);
    ui_pill::draw_viz(&mut pill3, &l3, &bars, 2);

    p1.viz_style = 3;
    let (mut pill4, l4) = render_pill(&p1);
    ui_pill::draw_viz(&mut pill4, &l4, &bars, 3);
    println!("pill widths: {} {} {} {}", pill1.w, pill2.w, pill3.w, pill4.w);

    // ---- mixer panel ----
    let apps = if std::env::var("TBM_ICON_DIR").is_ok() {
        vec![
            ui_mixer::MixerAppView { name: "Spotify".into(), icon: icon_png("spotify"), volume: 0.62, muted: false },
            ui_mixer::MixerAppView { name: "Discord".into(), icon: icon_png("discord"), volume: 0.45, muted: false },
            ui_mixer::MixerAppView { name: "Microsoft Edge".into(), icon: icon_png("edge"), volume: 1.0, muted: false },
            ui_mixer::MixerAppView { name: "Steam".into(), icon: icon_png("steam"), volume: 0.58, muted: false },
            ui_mixer::MixerAppView { name: "VLC media player".into(), icon: icon_png("vlc"), volume: 0.80, muted: false },
            ui_mixer::MixerAppView { name: "System Sounds".into(), icon: None, volume: 0.0, muted: true },
        ]
    } else {
        vec![
            ui_mixer::MixerAppView { name: "Spotify".into(), icon: Some(app_icon([30, 215, 96])), volume: 0.75, muted: false },
            ui_mixer::MixerAppView { name: "Steam".into(), icon: Some(app_icon([30, 60, 110])), volume: 0.5, muted: false },
            ui_mixer::MixerAppView { name: "Microsoft Edge".into(), icon: Some(app_icon([40, 130, 190])), volume: 1.0, muted: false },
            ui_mixer::MixerAppView { name: "Discord".into(), icon: Some(app_icon([88, 101, 242])), volume: 0.0, muted: true },
            ui_mixer::MixerAppView { name: "System Sounds".into(), icon: None, volume: 0.8, muted: false },
            ui_mixer::MixerAppView { name: "vlc".into(), icon: Some(app_icon([230, 130, 30])), volume: 1.0, muted: false },
            ui_mixer::MixerAppView { name: "foobar2000".into(), icon: Some(app_icon([120, 120, 120])), volume: 0.3, muted: false },
        ]
    };
    let view = ui_mixer::MixerView {
        device_name: "Truthear Gate".into(),
        is_default: true,
        device_idx: 1,
        device_count: 2,
        master_volume: 0.62,
        master_muted: false,
        apps: apps.clone(),
        eq_available: true,
        eq: [4.5, 0.0, -3.0],
        scroll: 0,
        opacity: std::env::var("TBM_OP").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0),
    };
    // Supersampled like the real panel (redraw_mixer): render at 3x, box-downsample.
    let op = std::env::var("TBM_OP").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
    // TBM_SS > 1 outputs the panel above 1x (e.g. 2.0 = 704x878) for store screenshots that
    // display it larger than 100 %; supersample factor stays 3 so AA quality is unchanged.
    let ss = std::env::var("TBM_SS").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
    let (hov, drg) = if std::env::var("TBM_ICON_DIR").is_ok() {
        (None, None)
    } else {
        (Some(ui_mixer::Hit::AppMute(1)), Some(ui_mixer::Hit::AppTrack(0)))
    };
    set_scale(3.0 * ss);
    let (panel_hi, l) = ui_mixer::render_mixer(&view, hov, drg, op);
    set_scale(1.0);
    let down = std::env::var("TBM_DOWN").ok().and_then(|v| v.parse::<i32>().ok()).unwrap_or(3);
    let panel = panel_hi.downsample(down);
    let (panel_ref, _) = ui_mixer::render_mixer(&view, hov, drg, op);
    println!("panel_hi {}x{} panel {}x{} panel_ref {}x{}", panel_hi.w, panel_hi.h, panel.w, panel.h, panel_ref.w, panel_ref.h);
    println!("panel {}x{} height={}", panel.w, panel.h, l.height);

    let view2 = ui_mixer::MixerView {
        device_name: "LG ULTRAWIDE (AMD High Definition Audio Device)".into(),
        is_default: true,
        device_idx: 0,
        device_count: 2,
        master_volume: 1.0,
        master_muted: false,
        apps: apps[..2].to_vec(),
        eq_available: true,
        eq: [0.0, 0.0, 0.0],
        scroll: 0,
        opacity: 1.0,
    };
    let (panel2, _) = ui_mixer::render_mixer(&view2, Some(ui_mixer::Hit::Default), None, 1.0);

    let view3 = ui_mixer::MixerView {
        device_name: "Truthear Gate".into(),
        is_default: true,
        device_idx: 0,
        device_count: 1,
        master_volume: 0.0,
        master_muted: true,
        apps: Vec::new(),
        eq_available: false,
        eq: [0.0, 0.0, 0.0],
        scroll: 0,
        opacity: 1.0,
    };
    let (panel3, _) = ui_mixer::render_mixer(&view3, None, None, 1.0);

    // ---- menu ----
    let rows = vec![
        ui_popup::MenuRow::item("Show track title", Some(true)),
        ui_popup::MenuRow::item("Show volume button", Some(true)),
        ui_popup::MenuRow::item("Show visualizer", Some(true)),
        ui_popup::MenuRow::item("Hide when nothing is playing", Some(false)),
        ui_popup::MenuRow::item("Start with Windows", Some(true)),
        ui_popup::MenuRow::sep(),
        ui_popup::MenuRow::item("Reset position", None),
        ui_popup::MenuRow::item("Hide for now", None),
        ui_popup::MenuRow::sep(),
        ui_popup::MenuRow::item("Exit", None),
    ];
    let (menu, _) = ui_popup::render_menu(&rows, 2);

    // ---- contact sheet (dark desktop background) ----
    let w = 1640;
    let h = 900;
    let sc = scale();
    let mut sheet = Canvas::new_raw((w as f32 * sc) as i32, (h as f32 * sc) as i32);
    let sw = sheet.w;
    let sh = sheet.h;
    sheet.fill_rect(0, 0, sw, sh, Col::rgb(38, 44, 52));
    let q = |v: f32| -> i32 { (v * sc).round() as i32 };
    blit(&mut sheet, &pill1, q(20.0), q(20.0));
    blit(&mut sheet, &pill2, q(20.0), q(62.0));
    blit(&mut sheet, &pill3, q(20.0), q(104.0));
    blit(&mut sheet, &pill4, q(20.0), q(146.0));
    blit(&mut sheet, &menu, q(1250.0), q(200.0));
    blit(&mut sheet, &panel, q(20.0), q(200.0));
    blit(&mut sheet, &panel2, q(400.0), q(200.0));
    blit(&mut sheet, &panel3, q(780.0), q(200.0));

    let mut rgba = Vec::with_capacity((sw * sh) as usize * 4);
    for p in &sheet.px {
        let a = (p >> 24) & 0xFF;
        let r = ((p >> 16) & 0xFF) as u32 * 255 / a.max(1);
        let g = ((p >> 8) & 0xFF) as u32 * 255 / a.max(1);
        let b = (p & 0xFF) as u32 * 255 / a.max(1);
        rgba.push(r as u8);
        rgba.push(g as u8);
        rgba.push(b as u8);
        rgba.push(255);
    }
    image::save_buffer(&out, &rgba, sw as u32, sh as u32, image::ColorType::Rgba8).unwrap();
    println!("saved {}", out);

    // Optional: dump each element with straight alpha for compositing store screenshots.
    if let Ok(dir) = std::env::var("TBM_PARTS") {
        let _ = std::fs::create_dir_all(&dir);
        let save = |name: &str, c: &Canvas| {
            let mut rgba = Vec::with_capacity((c.w * c.h) as usize * 4);
            for p in &c.px {
                let a = (p >> 24) & 0xFF;
                let un = |v: u32| -> u8 {
                    if a == 0 {
                        0
                    } else {
                        ((v * 255 + a / 2) / a).min(255) as u8
                    }
                };
                rgba.push(un((p >> 16) & 0xFF));
                rgba.push(un((p >> 8) & 0xFF));
                rgba.push(un(p & 0xFF));
                rgba.push(a as u8);
            }
            image::save_buffer(format!("{}/{}.png", dir, name), &rgba, c.w as u32, c.h as u32, image::ColorType::Rgba8).unwrap();
        };
        save("pill_bars", &pill1);
        save("pill_segments", &pill2);
        save("pill_mirror", &pill3);
        save("pill_wave", &pill4);
        save("panel_full", &panel);
        save("panel_default_2apps", &panel2);
        save("panel_no_eq", &panel3);
        save("menu", &menu);
        println!("parts saved to {}", dir);
    }
}

impl ui_pill::PillState {
    fn clone_state(&self) -> Self {
        Self {
            title: self.title.clone(),
            artist: self.artist.clone(),
            playing: self.playing,
            art: self.art.clone(),
            show_title: self.show_title,
            show_volume: self.show_volume,
            show_viz: self.show_viz,
            muted: self.muted,
            volume: self.volume,
            hover: self.hover,
            viz_style: self.viz_style,
        }
    }
}
