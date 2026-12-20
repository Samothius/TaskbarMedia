//! Pill rendering/layout.

use crate::icons::draw_icon;
use crate::render::*;
use crate::viz::{BARS, BAR_GAP, BAR_W, VIZ_H, VIZ_W};

pub const PILL_H: i32 = 32;
pub const BTN: i32 = 26;

/// Fixed pixel width of the track-title slot: the pill never changes width between tracks.
pub const TITLE_W: i32 = 172;
/// Hard character cap for "Artist — Title" so every track reads similarly.
pub const TITLE_CHARS: usize = 27;

pub struct PillState {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub art: Option<ImageRgba>,
    pub show_title: bool,
    pub show_volume: bool,
    pub show_viz: bool,
    pub muted: bool,
    pub volume: f32,
    pub hover: i32, // 0 prev, 1 play, 2 next, 3 volume, 4 visualizer, -1 none
    pub viz_style: usize,
}

pub struct PillLayout {
    pub width: i32,
    pub buttons: [(i32, i32, i32, i32); 4], // x, y, w, h for prev/play/next/vol
    pub has_art: bool,
    pub has_title: bool,
    pub has_volume: bool,
    pub has_viz: bool,
    pub viz_x: i32,
}

pub fn pill_text(state: &PillState) -> String {
    if state.title.trim().is_empty() {
        String::new()
    } else if state.artist.trim().is_empty() {
        state.title.clone()
    } else {
        format!("{} — {}", state.artist, state.title)
    }
}

/// Character-capped, pixel-fitted title text that always fits the fixed TITLE_W slot.
fn title_line(text: &str) -> String {
    let capped: String = if text.chars().count() > TITLE_CHARS {
        text.chars().take(TITLE_CHARS - 1).collect::<String>() + "…"
    } else {
        text.to_string()
    };
    fit_text(&capped, FONT_UI, 12.0, false, TITLE_W)
}

pub fn pill_layout(state: &PillState) -> PillLayout {
    let mut x = 4;
    let has_art = state.show_title && state.art.is_some();
    if has_art {
        x += 4 + 22 + 6;
    }
    let has_viz = state.show_viz;
    let viz_x = x + 2;
    if has_viz {
        x += 2 + VIZ_W + 6;
    }
    let mut has_title = false;
    let text = pill_text(state);
    if state.show_title && !text.is_empty() {
        has_title = true;
        // Fixed slot: the pill width is identical for every track.
        x += 2 + TITLE_W + 6;
    }
    let prev_x = x;
    x += BTN * 3;
    let has_volume = state.show_volume;
    // 7 px divider gutter between the transport buttons and the volume button. The icon
    // boxes are padded (6 px around a 14 px glyph, 5 px around the 15 px volume glyph), so
    // 7 px + padding leaves equal 11 px ink gaps on both sides of the 1 px divider line.
    let vol_x = x + 7;
    if has_volume {
        x = vol_x + BTN + 1; // 1 px balances the 8 px left margin of the album art
    } else {
        x += 4; // right padding
    }
    let by = (PILL_H - BTN) / 2;
    let buttons = [
        (prev_x, by, BTN, BTN),
        (prev_x + BTN, by, BTN, BTN),
        (prev_x + BTN * 2, by, BTN, BTN),
        (vol_x, by, BTN, BTN),
    ];
    PillLayout { width: x, buttons, has_art, has_title, has_volume, has_viz, viz_x }
}

pub fn render_pill(state: &PillState) -> (Canvas, PillLayout) {
    let layout = pill_layout(state);
    let mut c = Canvas::new(layout.width, PILL_H);

    // body + 1px border
    let w = layout.width as f32;
    let h = PILL_H as f32;
    c.fill_round_rect(0.5, 0.5, w - 0.5, h - 0.5, 5.5, Col::argb(46, 255, 255, 255));
    c.fill_round_rect(1.5, 1.5, w - 1.5, h - 1.5, 4.5, Col::argb(240, 18, 19, 19));

    let icon_col = Col::rgb(230, 237, 239);

    if state.hover >= 0 && state.hover < 4 {
        let b = layout.buttons[state.hover as usize];
        if state.hover != 3 || layout.has_volume {
            c.fill_round_rect(b.0 as f32, b.1 as f32, (b.0 + b.2) as f32, (b.1 + b.3) as f32, 4.0, Col::argb(38, 255, 255, 255));
        }
    }

    if state.hover == 4 && layout.has_viz {
        c.fill_round_rect(
            (layout.viz_x - 3) as f32,
            3.0,
            (layout.viz_x + VIZ_W + 3) as f32,
            (PILL_H - 3) as f32,
            4.0,
            Col::argb(30, 255, 255, 255),
        );
    }

    let mut x = 4;
    if layout.has_art {
        let ax = x + 4;
        c.fill_round_rect(ax as f32, 5.0, (ax + 22) as f32, 27.0, 3.0, Col::argb(26, 255, 255, 255));
        if let Some(art) = &state.art {
            c.draw_image(art, ax, 5, 3.0);
        }
        x = ax + 22 + 6;
    }
    if layout.has_viz {
        // slot reserved for the bars; they are blitted later by draw_viz()
        x += 2 + VIZ_W + 6;
    }
    let text = pill_text(state);
    if layout.has_title && !text.is_empty() {
        let fitted = title_line(&text);
        let m = text_mask(&fitted, FONT_UI, 12.0, false);
        let ty = (PILL_H - m.h) / 2;
        c.draw_mask(&m, x + 2, ty, Col::rgb(190, 201, 205));
    }

    let glyphs = [
        (0usize, "prev"),
        (1, if state.playing { "pause" } else { "play" }),
        (2, "next"),
    ];
    for (idx, name) in glyphs {
        let b = layout.buttons[idx];
        let s = 14;
        draw_icon(&mut c, name, b.0 + (b.2 - s) / 2, b.1 + (b.3 - s) / 2, s, icon_col);
    }

    if layout.has_volume {
        // Centre the divider on the *visible ink*, not the padded 26 px hit boxes: the next
        // icon's ink ends 16 px into its box and the volume icon's ink starts 7 px in
        // (both icons have transparent margins inside their 24-unit grid).
        let sep_x = (layout.buttons[2].0 + 16 + layout.buttons[3].0 + 7) / 2;
        c.fill_rect(sep_x, 8, sep_x + 1, 24, Col::argb(38, 255, 255, 255));
        let b = layout.buttons[3];
        let s = 15;
        let col = if state.muted { Col::rgb(240, 122, 122) } else { icon_col };
        draw_icon(&mut c, if state.muted { "mute" } else { "volume" }, b.0 + (b.2 - s) / 2, b.1 + (b.3 - s) / 2, s, col);
    }

    (c, layout)
}

/// Number of visualizer styles (click the visualizer on the pill to cycle).
pub const VIZ_STYLES: usize = 4;

pub fn viz_style_name(style: usize) -> &'static str {
    match style % VIZ_STYLES {
        0 => "Bars",
        1 => "Dots",
        2 => "Mirror",
        _ => "Wave",
    }
}

fn viz_col(b: f32) -> Col {
    if b <= 0.004 {
        Col::rgb(52, 76, 88)
    } else {
        let mix = |lo: u8, hi: u8| (lo as f32 + (hi as f32 - lo as f32) * b) as u8;
        Col::rgb(mix(47, 122), mix(169, 216), mix(224, 255))
    }
}

/// Draws the visualizer into the reserved slot (call after the base pill is rendered).
pub fn draw_viz(c: &mut Canvas, layout: &PillLayout, bars: &[f32; BARS], style: usize) {
    if !layout.has_viz {
        return;
    }
    let top = (PILL_H - VIZ_H) / 2;
    let bottom = top + VIZ_H;
    let cy = PILL_H as f32 / 2.0;
    let x0 = layout.viz_x;
    match style % VIZ_STYLES {
        0 => {
            // Bars: classic spectrum, growing from the bottom.
            for i in 0..BARS {
                let x = x0 + i as i32 * (BAR_W + BAR_GAP);
                let b = bars[i].clamp(0.0, 1.0);
                let h = 2 + (b * (VIZ_H - 2) as f32).round() as i32;
                c.fill_round_rect(x as f32, (bottom - h) as f32, (x + BAR_W) as f32, bottom as f32, 1.5, viz_col(b));
            }
        }
        1 => {
            // Dots: three stacked LEDs per band.
            for i in 0..BARS {
                let cx = (x0 + i as i32 * (BAR_W + BAR_GAP)) as f32 + 1.5;
                let b = bars[i].clamp(0.0, 1.0);
                for k in 0..3 {
                    let y = bottom as f32 - 2.0 - k as f32 * 7.0;
                    let on = b > [0.10f32, 0.42, 0.78][k];
                    let col = if on {
                        viz_col(b.max(0.38 + 0.24 * k as f32))
                    } else {
                        Col::rgb(42, 58, 66)
                    };
                    c.fill_circle(cx, y, 1.7, col);
                }
            }
        }
        2 => {
            // Mirror: symmetric bars growing from the centre line.
            for i in 0..BARS {
                let x = x0 + i as i32 * (BAR_W + BAR_GAP);
                let b = bars[i].clamp(0.0, 1.0);
                let h = 1.5 + b * (VIZ_H as f32 / 2.0 - 1.5);
                c.fill_round_rect(x as f32, cy - h, (x + BAR_W) as f32, cy + h, 1.5, viz_col(b));
            }
        }
        _ => {
            // Wave: a smoothed curve running through the band levels, dots on each band.
            let mut pts = [(0.0f32, 0.0f32); BARS];
            for i in 0..BARS {
                let cx = (x0 + i as i32 * (BAR_W + BAR_GAP)) as f32 + 1.5;
                let b = bars[i].clamp(0.0, 1.0);
                pts[i] = (cx, bottom as f32 - 1.5 - b * (VIZ_H as f32 - 3.0));
            }
            for i in 0..BARS - 1 {
                let (xa, ya) = pts[i];
                let (xb, yb) = pts[i + 1];
                let steps = (((xb - xa) * 2.0) as i32).max(1);
                for s in 0..steps {
                    let t = s as f32 / steps as f32;
                    let sm = 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
                    let x = xa + (xb - xa) * t;
                    let y = ya + (yb - ya) * sm;
                    let lev = bars[i] * (1.0 - t) + bars[i + 1] * t;
                    c.fill_circle(x, y, 1.25, viz_col(lev.clamp(0.0, 1.0)));
                }
            }
            for i in 0..BARS {
                c.fill_circle(pts[i].0, pts[i].1, 1.9, viz_col(bars[i].clamp(0.0, 1.0)));
            }
        }
    }
}
