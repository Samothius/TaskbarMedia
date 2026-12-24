//! Mixer panel (EarTrumpet-style flyout): output device switch, master + per-app volume, 3-band EQ.

use crate::icons::{draw_icon, draw_icon_centered};
use crate::render::*;

pub const PANEL_W: i32 = 352;
const PAD: i32 = 10;
const HEADER_H: i32 = 30;
const DEV_ROW: i32 = 32;
const MASTER_ROW: i32 = 34;
const SEP: i32 = 9;
const LABEL_H: i32 = 18;
pub const APP_ROW: i32 = 34;
const EQ_LABEL_H: i32 = 22;
const EQ_COL_H: i32 = 34;
const BOTTOM: i32 = 8;
const OP_ROW: i32 = 30;
/// Lowest panel opacity the slider can reach. Below ~65 % the muted labels (section headers,
/// dB values) wash out over bright wallpapers, so that is the floor.
pub const OP_MIN: f32 = 0.65;
/// Same floor as a whole percent (settings store / slider clamp).
pub const OP_MIN_PCT: i32 = 65;
pub const MAX_APPS: usize = 9;

const TRACK_H: f32 = 4.0;
const THUMB_R: f32 = 6.0;

const COL_TEXT: Col = Col::rgb(232, 238, 240);
const COL_MUTED: Col = Col::rgb(150, 161, 165);
const COL_DIM: Col = Col::rgb(112, 122, 126);
const COL_ACCENT: Col = Col::rgb(76, 194, 255);
const COL_DANGER: Col = Col::rgb(240, 122, 122);
const COL_HOVER: Col = Col::rgb(42, 45, 48);
const COL_TRACK: Col = Col::rgb(52, 56, 60);
const COL_ACCENT_DIM: Col = Col::rgb(64, 88, 102);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Prev,
    Next,
    Cycle,
    Default,
    MasterMute,
    MasterTrack,
    AppTrack(usize),
    AppMute(usize),
    EqTrack(usize),
    EqReset,
    OpacityTrack,
}

#[derive(Clone)]
pub struct MixerAppView {
    pub name: String,
    pub icon: Option<ImageRgba>,
    pub volume: f32,
    pub muted: bool,
}

pub struct MixerView {
    pub device_name: String,
    pub is_default: bool,
    pub device_idx: usize,
    pub device_count: usize,
    pub master_volume: f32,
    pub master_muted: bool,
    pub apps: Vec<MixerAppView>,
    pub eq_available: bool,
    pub eq: [f32; 3],
    pub scroll: usize,
    /// Panel background opacity, 0.3..=1.0.
    pub opacity: f32,
}

pub struct MixerLayout {
    pub height: i32,
    pub prev: (i32, i32, i32, i32),
    pub next: (i32, i32, i32, i32),
    pub cycle: (i32, i32, i32, i32),
    pub default: (i32, i32, i32, i32),
    pub master_mute: (i32, i32, i32, i32),
    pub master_track: (i32, i32, i32),
    pub apps_y: i32,
    pub app_track: (i32, i32),
    pub app_mute_x: i32,
    pub eq_tracks: [(i32, i32, i32); 3],
    pub eq_reset: (i32, i32, i32, i32),
    pub opacity_track: (i32, i32, i32),
    pub shown: Vec<usize>,
    pub has_more: bool,
}

fn rect_contains(r: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

fn visible_apps(total: usize, scroll: usize) -> (Vec<usize>, bool) {
    if total == 0 {
        return (Vec::new(), false);
    }
    let max_scroll = total.saturating_sub(MAX_APPS);
    let s = scroll.min(max_scroll);
    let shown: Vec<usize> = (s..(s + MAX_APPS).min(total)).collect();
    (shown, total > MAX_APPS)
}

pub fn mixer_layout(view: &MixerView) -> MixerLayout {
    let header_y = 0;
    let dev_top = header_y + HEADER_H;
    let master_top = dev_top + DEV_ROW;
    let sep1 = master_top + MASTER_ROW;
    let label_top = sep1 + SEP;
    let apps_top = label_top + LABEL_H;

    let (shown, has_more) = visible_apps(view.apps.len(), view.scroll);
    let apps_h = if shown.is_empty() { 30 } else { shown.len() as i32 * APP_ROW };
    let sep2 = apps_top + apps_h;
    let eq_top = sep2 + SEP;
    let eq_h = if view.eq_available { EQ_LABEL_H + EQ_COL_H } else { EQ_LABEL_H };
    let op_top = eq_top + eq_h + SEP;
    let height = op_top + OP_ROW + BOTTOM;

    // header right side
    let next = (PANEL_W - 28, dev_top + 3, 22, 26);
    let prev = (4, dev_top + 3, 22, 26);
    let default = if view.is_default {
        (0, 0, 0, 0)
    } else {
        (next.0 - 8 - 72, dev_top + 4, 72, 24)
    };
    let cycle = (26, dev_top + 1, (if view.is_default { next.0 } else { default.0 }) - 26 - 2, dev_top + DEV_ROW - dev_top - 2);
    let master_mute = (8, master_top + 5, 28, 24);
    let master_track = (44, 300, master_top + MASTER_ROW / 2);

    let app_track = (160, 252);
    let app_mute_x = 312;

    let eq_label_top = eq_top;
    let col_w = (PANEL_W - 2 * PAD) / 3;
    let eq_track_y = eq_label_top + EQ_LABEL_H + 22;
    let mut eq_tracks = [(0, 0, 0); 3];
    for (i, t) in eq_tracks.iter_mut().enumerate() {
        let cx = PAD + col_w * i as i32;
        *t = (cx + 6, cx + col_w - 6, eq_track_y);
    }
    let eq_reset = (PANEL_W - PAD - 44, eq_label_top + 2, 44, 18);
    let opacity_track = (120, 300, op_top + OP_ROW / 2);

    MixerLayout {
        height,
        prev,
        next,
        cycle,
        default,
        master_mute,
        master_track,
        apps_y: apps_top,
        app_track,
        app_mute_x,
        eq_tracks,
        eq_reset,
        opacity_track,
        shown,
        has_more,
    }
}

pub fn hit_test(l: &MixerLayout, view: &MixerView, x: i32, y: i32) -> Option<Hit> {
    if rect_contains(l.prev, x, y) {
        return Some(Hit::Prev);
    }
    if rect_contains(l.next, x, y) {
        return Some(Hit::Next);
    }
    if !view.is_default && rect_contains(l.default, x, y) {
        return Some(Hit::Default);
    }
    if rect_contains(l.cycle, x, y) {
        return Some(Hit::Cycle);
    }
    if rect_contains(l.master_mute, x, y) {
        return Some(Hit::MasterMute);
    }
    if (l.master_track.0 - 4..=l.master_track.1 + 4).contains(&x) && (y - l.master_track.2).abs() <= 11 {
        return Some(Hit::MasterTrack);
    }
    for (row, app_idx) in l.shown.iter().enumerate() {
        let cy = l.apps_y + row as i32 * APP_ROW + APP_ROW / 2;
        if (cy - 15..=cy + 15).contains(&y) {
            if (l.app_track.0 - 4..=l.app_track.1 + 4).contains(&x) {
                return Some(Hit::AppTrack(*app_idx));
            }
            let mr = (l.app_mute_x - 12, cy - 12, 24, 24);
            if rect_contains(mr, x, y) {
                return Some(Hit::AppMute(*app_idx));
            }
        }
    }
    if (l.opacity_track.0 - 4..=l.opacity_track.1 + 4).contains(&x) && (y - l.opacity_track.2).abs() <= 11 {
        return Some(Hit::OpacityTrack);
    }
    if view.eq_available {
        for (i, t) in l.eq_tracks.iter().enumerate() {
            let in_x = x >= t.0 - 4 && x <= t.1 + 4;
            let in_y = (y - t.2).abs() <= 14 || (y - (t.2 - 14)).abs() <= 14;
            if in_x && in_y {
                return Some(Hit::EqTrack(i));
            }
        }
        if view.eq.iter().any(|g| g.abs() > 0.01) && rect_contains(l.eq_reset, x, y) {
            return Some(Hit::EqReset);
        }
    }
    None
}

fn h_slider(c: &mut Canvas, x0: i32, x1: i32, y: i32, frac: f32, active: bool, dim: bool) {
    let frac = frac.clamp(0.0, 1.0);
    let cy = y as f32;
    c.fill_round_rect(x0 as f32, cy - TRACK_H / 2.0, x1 as f32, cy + TRACK_H / 2.0, TRACK_H / 2.0, COL_TRACK);
    let cx = x0 as f32 + frac * (x1 - x0) as f32;
    if cx > x0 as f32 + 1.0 {
        let fill = if dim { COL_ACCENT_DIM } else { COL_ACCENT };
        c.fill_round_rect(x0 as f32, cy - TRACK_H / 2.0, cx, cy + TRACK_H / 2.0, TRACK_H / 2.0, fill);
    }
    let r = if active { THUMB_R + 1.0 } else { THUMB_R };
    c.fill_circle(cx, cy, r + 1.5, Col::rgb(21, 22, 24));
    let thumb = if dim {
        Col::rgb(140, 150, 154)
    } else if active {
        Col::rgb(255, 255, 255)
    } else {
        Col::rgb(226, 236, 240)
    };
    c.fill_circle(cx, cy, r, thumb);
}

fn eq_slider(c: &mut Canvas, x0: i32, x1: i32, y: i32, db: f32, active: bool) {
    let cy = y as f32;
    let mid = (x0 + x1) as f32 / 2.0;
    c.fill_round_rect(x0 as f32, cy - 2.0, x1 as f32, cy + 2.0, 2.0, COL_TRACK);
    c.fill_rect((mid - 0.5) as i32, y - 5, (mid + 0.5) as i32 + 1, y + 5, Col::rgb(78, 84, 88));
    let frac = ((db.clamp(-12.0, 12.0) + 12.0) / 24.0) as f32;
    let cx = x0 as f32 + frac * (x1 - x0) as f32;
    let lo = mid.min(cx);
    let hi = mid.max(cx);
    if hi - lo > 1.0 {
        c.fill_round_rect(lo, cy - 2.0, hi, cy + 2.0, 2.0, COL_ACCENT);
    }
    let r = if active { THUMB_R } else { THUMB_R - 0.5 };
    c.fill_circle(cx, cy, r + 1.5, Col::rgb(21, 22, 24));
    c.fill_circle(cx, cy, r, if active { Col::rgb(255, 255, 255) } else { Col::rgb(226, 236, 240) });
}

fn device_label(name: &str, max_w: i32) -> String {
    if measure_text(name, FONT_UI, 12.0, false).0 <= max_w {
        return name.to_string();
    }
    // Prefer dropping the "(driver description)" suffix over cutting mid-word.
    if let Some(base) = name.split(" (").next() {
        if base.len() < name.len() && measure_text(base, FONT_UI, 12.0, false).0 <= max_w {
            return base.to_string();
        }
    }
    fit_text(name, FONT_UI, 12.0, false, max_w)
}

fn text_right(c: &mut Canvas, text: &str, font: &str, px: f32, right: i32, cy: i32, col: Col) {
    let m = text_mask(text, font, px, false);
    c.draw_mask(&m, right - m.w, cy - m.h / 2, col);
}

/// Supersample factor used by the app for the mixer panel (see `redraw_mixer`).
pub const SS: i32 = 3;

thread_local! {
    /// The two full-panel background fills are the most expensive thing the mixer draws
    /// (~11 ms each at 3x supersampling) and only depend on size and DPI scale. Render them
    /// once, supersample-downsample once, and cache the result; the text / sliders / hover
    /// highlights are drawn on a transparent layer above it and composited per frame, so the
    /// panel opacity costs two multiplies per pixel instead of a rebuild.
    static BG_CACHE: std::cell::RefCell<Option<(u64, Canvas)>> = std::cell::RefCell::new(None);
}

fn bg_key(w: f32, h: f32, s: f32, ss: i32) -> u64 {
    let mut k = w.to_bits() as u64;
    k = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (h.to_bits() as u64);
    k = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (s.to_bits() as u64);
    k = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (ss as u64);
    k
}

fn panel_bg(w: f32, h: f32, opacity: f32, ss: i32) -> Canvas {
    let key = bg_key(w, h, scale(), ss);
    let hit = BG_CACHE.with(|b| {
        let b = b.borrow();
        match b.as_ref() {
            Some((k, c)) if *k == key => Some(c.clone()),
            _ => None,
        }
    });
    let mut c = match hit {
        Some(c) => c,
        None => {
            let mut hi = Canvas::new(PANEL_W, h as i32);
            hi.fill_round_rect(0.5, 0.5, w - 0.5, h - 0.5, 8.5, Col::argb(255, 58, 62, 66));
            hi.fill_round_rect(1.5, 1.5, w - 1.5, h - 1.5, 7.5, Col::argb(255, 21, 22, 24));
            let lo = hi.downsample(ss);
            BG_CACHE.with(|b| *b.borrow_mut() = Some((key, lo.clone())));
            lo
        }
    };
    // Background only: text, bars and buttons stay opaque on top of the translucent panel.
    let k = (255.0 * opacity.clamp(0.30, 1.0)).round() as u32;
    if k < 255 {
        for p in c.px.iter_mut() {
            let a = (((*p >> 24) & 0xFF) * k + 127) / 255;
            let r = (((*p >> 16) & 0xFF) * k + 127) / 255;
            let g = (((*p >> 8) & 0xFF) * k + 127) / 255;
            let b = ((*p & 0xFF) * k + 127) / 255;
            *p = (a << 24) | (r << 16) | (g << 8) | b;
        }
    }
    c
}

/// Composites the supersampled content layer over the (already downsampled) background.
fn composite(bg: &Canvas, content: &Canvas) -> Canvas {
    let mut out = content.clone();
    for (i, p) in out.px.iter_mut().enumerate() {
        let c = *p;
        let ca = (c >> 24) & 0xFF;
        let b = bg.px[i];
        if ca == 255 {
            continue;
        }
        let inv = 255 - ca;
        let r = ((c >> 16) & 0xFF) + ((((b >> 16) & 0xFF) * inv + 127) / 255);
        let g = ((c >> 8) & 0xFF) + ((((b >> 8) & 0xFF) * inv + 127) / 255);
        let bl = (c & 0xFF) + (((b & 0xFF) * inv + 127) / 255);
        let a = ca + ((((b >> 24) & 0xFF) * inv + 127) / 255);
        *p = (a.min(255) << 24) | (r.min(255) << 16) | (g.min(255) << 8) | bl.min(255);
    }
    out
}

/// Full panel: content layer rendered (and supersample-downsampled) over the cached background.
pub fn render_mixer(view: &MixerView, hover: Option<Hit>, drag: Option<Hit>, opacity: f32) -> (Canvas, MixerLayout) {
    render_mixer_ss(view, hover, drag, opacity, SS)
}

/// Same, with an explicit supersample factor (the app uses `SS`; the preview/screenshot tool
/// renders at the 4x scale cap and downsamples by 2 to get a 2x asset).
pub fn render_mixer_ss(
    view: &MixerView,
    hover: Option<Hit>,
    drag: Option<Hit>,
    opacity: f32,
    ss: i32,
) -> (Canvas, MixerLayout) {
    let (content, l) = render_content(view, hover, drag, ss);
    let w = PANEL_W as f32;
    let h = l.height as f32;
    let bg = panel_bg(w, h, opacity, ss);
    (composite(&bg, &content), l)
}

/// Panel content (everything except the background) drawn on a transparent canvas at the
/// current render scale, then supersample-downsampled by `SS`.
fn render_content(view: &MixerView, hover: Option<Hit>, drag: Option<Hit>, ss: i32) -> (Canvas, MixerLayout) {
    let l = mixer_layout(view);
    let mut c = Canvas::new(PANEL_W, l.height);

    // ---- header -------------------------------------------------------------
    draw_icon(&mut c, "mixer", PAD, 8, 14, COL_ACCENT);
    let title = text_mask("Volume", FONT_SEMI, 12.5, false);
    c.draw_mask(&title, PAD + 21, 15 - title.h / 2, COL_TEXT);
    if view.device_count > 1 {
        text_right(&mut c, &format!("Device {}/{}", view.device_idx + 1, view.device_count), FONT_UI, 9.5, PANEL_W - PAD, 15, COL_MUTED);
    }

    // ---- device row ---------------------------------------------------------
    let dev_cy = l.prev.1 + l.prev.3 / 2;
    if hover == Some(Hit::Prev) {
        c.fill_round_rect(l.prev.0 as f32, l.prev.1 as f32, (l.prev.0 + l.prev.2) as f32, (l.prev.1 + l.prev.3) as f32, 4.0, COL_HOVER);
    }
    if hover == Some(Hit::Next) {
        c.fill_round_rect(l.next.0 as f32, l.next.1 as f32, (l.next.0 + l.next.2) as f32, (l.next.1 + l.next.3) as f32, 4.0, COL_HOVER);
    }
    draw_icon_centered(&mut c, "chevron-left", l.prev, 13, if view.device_count > 1 { COL_TEXT } else { COL_DIM });
    draw_icon_centered(&mut c, "chevron-right", l.next, 13, if view.device_count > 1 { COL_TEXT } else { COL_DIM });
    draw_icon(&mut c, "speaker", 28, dev_cy - 7, 14, COL_TEXT);

    let default_left = if view.is_default {
        // "Default" badge: dot + label right-aligned before the next chevron
        let label = "Default";
        let m = text_mask(label, FONT_UI, 9.5, false);
        let text_right_edge = l.next.0 - 6;
        c.fill_circle((text_right_edge - m.w - 9) as f32, dev_cy as f32, 2.6, COL_ACCENT);
        c.draw_mask(&m, text_right_edge - m.w, dev_cy - m.h / 2, COL_MUTED);
        text_right_edge - m.w - 18
    } else {
        l.default.0
    };
    let name_max = default_left - 48 - 8;
    let name = device_label(&view.device_name, name_max.max(40));
    let nm = text_mask(&name, FONT_UI, 12.0, false);
    c.draw_mask(&nm, 48, dev_cy - nm.h / 2, COL_TEXT);

    if !view.is_default {
        let r = l.default;
        let bg = if hover == Some(Hit::Default) { Col::rgb(56, 62, 68) } else { Col::rgb(40, 44, 48) };
        c.fill_round_rect(r.0 as f32, r.1 as f32, (r.0 + r.2) as f32, (r.1 + r.3) as f32, 12.0, bg);
        let m = text_mask("Set default", FONT_UI, 9.5, false);
        c.draw_mask(&m, r.0 + (r.2 - m.w) / 2, r.1 + (r.3 - m.h) / 2, Col::rgb(214, 224, 228));
    }

    // ---- master row ---------------------------------------------------------
    let m_cy = l.master_track.2;
    if hover == Some(Hit::MasterMute) {
        c.fill_round_rect(l.master_mute.0 as f32, l.master_mute.1 as f32, (l.master_mute.0 + l.master_mute.2) as f32, (l.master_mute.1 + l.master_mute.3) as f32, 4.0, COL_HOVER);
    }
    let mic = if view.master_muted { "mute" } else { "volume" };
    let micol = if view.master_muted { COL_DANGER } else { COL_TEXT };
    draw_icon_centered(&mut c, mic, l.master_mute, 16, micol);
    let mv = if view.master_muted { 0.0 } else { view.master_volume };
    let mactive = drag == Some(Hit::MasterTrack);
    h_slider(&mut c, l.master_track.0, l.master_track.1, m_cy, mv, mactive, view.master_muted);
    let mpct = if view.master_muted { "—".to_string() } else { format!("{}", (view.master_volume * 100.0).round() as i32) };
    text_right(&mut c, &mpct, FONT_UI, 11.0, PANEL_W - PAD, m_cy, if view.master_muted { COL_MUTED } else { Col::rgb(190, 201, 205) });

    // separator 1
    let s1y = m_cy + MASTER_ROW / 2 + SEP / 2;
    c.fill_rect(PAD, s1y, PANEL_W - PAD, s1y + 1, Col::rgb(44, 47, 50));

    // ---- applications -------------------------------------------------------
    let lab_cy = l.apps_y - LABEL_H / 2;
    let lab = text_mask("Applications", FONT_UI, 10.0, false);
    c.draw_mask(&lab, PAD, lab_cy - lab.h / 2, COL_MUTED);
    if l.has_more && !l.shown.is_empty() {
        let first = l.shown[0] + 1;
        let last = *l.shown.last().unwrap() + 1;
        text_right(&mut c, &format!("{}–{} of {}  ·  scroll", first, last, view.apps.len()), FONT_UI, 9.0, PANEL_W - PAD, lab_cy, COL_DIM);
    }

    if l.shown.is_empty() {
        let m = text_mask("No application is playing audio", FONT_UI, 10.5, false);
        c.draw_mask(&m, PAD, l.apps_y + 15 - m.h / 2, COL_DIM);
    }

    for (row, app_idx) in l.shown.iter().enumerate() {
        let Some(app) = view.apps.get(*app_idx) else { continue };
        let top = l.apps_y + row as i32 * APP_ROW;
        let cy = top + APP_ROW / 2;
        // icon (or fallback tile)
        match &app.icon {
            Some(img) => c.draw_image(img, PAD, cy - img.h / 2, 3.0),
            None => {
                c.fill_round_rect(PAD as f32, (cy - 8) as f32, (PAD + 16) as f32, (cy + 8) as f32, 4.0, Col::rgb(44, 48, 53));
                draw_icon(&mut c, "note", PAD + 2, cy - 6, 12, COL_MUTED);
            }
        }
        let nw = l.app_track.0 - 32 - 8;
        let name = fit_text(&app.name, FONT_UI, 12.0, false, nw);
        let nm = text_mask(&name, FONT_UI, 12.0, false);
        c.draw_mask(&nm, 32, cy - nm.h / 2, if app.muted { COL_MUTED } else { COL_TEXT });

        let av = if app.muted { 0.0 } else { app.volume };
        let active = drag == Some(Hit::AppTrack(*app_idx));
        h_slider(&mut c, l.app_track.0, l.app_track.1, cy, av, active, app.muted);

        let pct = if app.muted { "Mute".to_string() } else { format!("{}", (app.volume * 100.0).round() as i32) };
        text_right(&mut c, &pct, FONT_UI, 10.5, 292, cy, if app.muted { COL_MUTED } else { Col::rgb(176, 187, 191) });

        let mute_rect = (l.app_mute_x - 12, cy - 12, 24, 24);
        if hover == Some(Hit::AppMute(*app_idx)) {
            c.fill_round_rect(mute_rect.0 as f32, mute_rect.1 as f32, (mute_rect.0 + 24) as f32, (mute_rect.1 + 24) as f32, 4.0, COL_HOVER);
        }
        draw_icon_centered(
            &mut c,
            if app.muted { "mute" } else { "volume" },
            mute_rect,
            15,
            if app.muted { COL_DANGER } else { Col::rgb(196, 207, 211) },
        );
    }

    // separator 2
    let s2y = l.eq_tracks[0].2 - EQ_COL_H - 22 - SEP + SEP / 2 + 1;
    let _ = s2y;
    let sep2_y = l.eq_tracks[0].2 - (EQ_LABEL_H + 22) - SEP + SEP / 2;
    c.fill_rect(PAD, sep2_y, PANEL_W - PAD, sep2_y + 1, Col::rgb(44, 47, 50));

    // ---- equalizer ----------------------------------------------------------
    let eq_label_cy = l.eq_reset.1 + l.eq_reset.3 / 2;
    draw_icon(&mut c, "eq", PAD, eq_label_cy - 6, 12, if view.eq_available { COL_ACCENT } else { COL_DIM });
    let et = text_mask("Equalizer", FONT_SEMI, 11.0, false);
    c.draw_mask(&et, PAD + 19, eq_label_cy - et.h / 2, if view.eq_available { COL_TEXT } else { COL_MUTED });
    if !view.eq_available {
        text_right(&mut c, "Equalizer APO not found", FONT_UI, 9.5, PANEL_W - PAD, eq_label_cy, COL_DIM);
    } else {
        if view.eq.iter().any(|g| g.abs() > 0.01) {
            if hover == Some(Hit::EqReset) {
                let r = l.eq_reset;
                c.fill_round_rect(r.0 as f32, r.1 as f32, (r.0 + r.2) as f32, (r.1 + r.3) as f32, 4.0, COL_HOVER);
            }
            text_right(&mut c, "Reset", FONT_UI, 10.0, PANEL_W - PAD, eq_label_cy, COL_MUTED);
        }
        let labels = ["Bass", "Mid", "Treble"];
        for i in 0..3 {
            let (x0, x1, ty) = l.eq_tracks[i];
            let col_l = x0;
            let lm = text_mask(labels[i], FONT_UI, 10.0, false);
            c.draw_mask(&lm, col_l, ty - 22 - lm.h / 2, COL_MUTED);
            let g = view.eq[i];
            let vs = format!("{:+.1} dB", g);
            let vm = text_mask(&vs, FONT_UI, 9.5, false);
            c.draw_mask(&vm, col_l + lm.w + 5, ty - 22 - vm.h / 2, if g.abs() > 0.01 { COL_ACCENT } else { COL_DIM });
            eq_slider(&mut c, x0, x1, ty, g, drag == Some(Hit::EqTrack(i)));
        }
    }

    // ---- panel opacity -------------------------------------------------------
    let sep3_y = l.opacity_track.2 - OP_ROW / 2 - SEP / 2;
    c.fill_rect(PAD, sep3_y, PANEL_W - PAD, sep3_y + 1, Col::rgb(44, 47, 50));
    let ocy = l.opacity_track.2;
    let olab = text_mask("Panel opacity", FONT_UI, 11.0, false);
    c.draw_mask(&olab, PAD, ocy - olab.h / 2, COL_MUTED);
    let ofrac = ((view.opacity - OP_MIN) / (1.0 - OP_MIN)).clamp(0.0, 1.0);
    h_slider(&mut c, l.opacity_track.0, l.opacity_track.1, ocy, ofrac, drag == Some(Hit::OpacityTrack), false);
    let opct = format!("{}%", (view.opacity * 100.0).round() as i32);
    text_right(&mut c, &opct, FONT_UI, 11.0, PANEL_W - PAD, ocy, Col::rgb(190, 201, 205));

    (c.downsample(ss), l)
}

/// Cheap state key so the panel only re-renders when something visible changed.
pub fn view_signature(view: &MixerView, scroll: usize) -> u64 {
    fn fnv(h: &mut u64, v: u64) {
        *h ^= v;
        *h = h.wrapping_mul(0x100000001b3);
    }
    fn fstr(h: &mut u64, t: &str) {
        for b in t.bytes() {
            fnv(h, b as u64);
        }
        fnv(h, 0xffff);
    }
    let mut h: u64 = 0xcbf29ce484222325;
    fstr(&mut h, &view.device_name);
    fnv(&mut h, view.is_default as u64);
    fnv(&mut h, view.device_idx as u64);
    fnv(&mut h, view.device_count as u64);
    fnv(&mut h, (view.master_volume * 200.0).round() as u64);
    fnv(&mut h, view.master_muted as u64);
    fnv(&mut h, view.eq_available as u64);
    for g in view.eq {
        fnv(&mut h, ((g + 12.0) * 10.0).round() as u64);
    }
    fnv(&mut h, (view.opacity * 100.0).round() as u64);
    fnv(&mut h, scroll as u64);
    fnv(&mut h, view.apps.len() as u64);
    for a in &view.apps {
        fstr(&mut h, &a.name);
        fnv(&mut h, (a.volume * 200.0).round() as u64);
        fnv(&mut h, a.muted as u64);
        fnv(&mut h, a.icon.is_some() as u64);
    }
    h
}
