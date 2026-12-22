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
        0 => "Spectrum",
        1 => "Segments",
        2 => "Mirror",
        _ => "Wave",
    }
}

// ---------------------------------------------------------------------------
// Visualizer drawing.
//
// The slot is tiny (43 x 20 logical px), so everything below is rasterised in PHYSICAL
// pixels straight from signed distance fields: a 1-physical-pixel anti-aliasing band, a
// vertical colour gradient per shape, and a soft exponential halo (glow) around it. Bar
// heights are floats (sub-pixel), which is what makes the motion glide instead of
// stepping from pixel row to pixel row. Colours come from a neon ramp that runs across
// the bands (bass cyan → treble amber).
// ---------------------------------------------------------------------------

/// Spectrum across the bands: cyan → azure → indigo → violet → pink. Kept in the cool range
/// so it sits next to the pill's cyan accent instead of turning into generic RGB rainbow.
const RAMP: [(f32, [f32; 3]); 5] = [
    (0.00, [34.0, 222.0, 255.0]),
    (0.30, [72.0, 150.0, 255.0]),
    (0.58, [126.0, 110.0, 255.0]),
    (0.82, [198.0, 96.0, 248.0]),
    (1.00, [255.0, 108.0, 190.0]),
];

fn ramp(t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    for w in RAMP.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * k,
                c0[1] + (c1[1] - c0[1]) * k,
                c0[2] + (c1[2] - c0[2]) * k,
            ];
        }
    }
    RAMP[RAMP.len() - 1].1
}

/// Scales a colour by `gain` and lifts it toward white by `white` (0..1).
#[inline]
fn shade(rgb: [f32; 3], gain: f32, white: f32) -> Col {
    let g = gain.clamp(0.0, 1.6);
    let w = white.clamp(0.0, 1.0);
    let c = |v: f32| (v * g * (1.0 - w) + 255.0 * w).clamp(0.0, 255.0).round() as u8;
    Col::rgb(c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

#[inline]
fn alpha(col: Col, a: f32) -> Col {
    col.with_a((a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Coverage of a pixel whose centre lies `d` physical px inside (negative) the shape edge.
#[inline]
fn aa(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// A rounded bar with a vertical gradient and a soft glow around it.
/// `center_dim` = gradient is dim at `cy` and bright at both ends (mirror style),
/// otherwise dim at the bottom and bright at the top. `intensity` dims idle stubs.
#[allow(clippy::too_many_arguments)]
fn glow_bar(
    c: &mut Canvas,
    xa: f32,
    ya: f32,
    xb: f32,
    yb: f32,
    radius: f32,
    rgb: [f32; 3],
    intensity: f32,
    center_dim: bool,
    cy: f32,
) {
    let s = c.s;
    let m = 2.6f32;
    let px0 = ((xa - m) * s).floor() as i32;
    let px1 = ((xb + m) * s).ceil() as i32 + 1;
    let py0 = ((ya - m) * s).floor() as i32;
    let py1 = ((yb + m) * s).ceil() as i32 + 1;
    let (sx0, sy0, sx1, sy1, r) = (xa * s, ya * s, xb * s, yb * s, radius * s);
    let cy_p = cy * s;
    let sigma = 0.95 * s;
    let half = ((yb - ya) * 0.5 * s).max(1.0);
    for py in py0..py1 {
        let yc = py as f32 + 0.5;
        let t = if center_dim {
            ((yc - cy_p).abs() / half).clamp(0.0, 1.0)
        } else {
            ((sy1 - yc) / (sy1 - sy0).max(1.0)).clamp(0.0, 1.0)
        };
        let body = shade(rgb, (0.64 + 0.36 * t) * intensity, 0.30 * t * t);
        let halo = alpha(shade(rgb, 1.0, 0.10), 0.26 * (0.30 + 0.70 * t) * intensity);
        for px in px0..px1 {
            let xc = px as f32 + 0.5;
            let d = round_rect_sdf(xc, yc, sx0, sy0, sx1, sy1, r);
            if d <= 0.5 {
                c.put(px, py, body, aa(d));
            } else {
                let g = (-d / sigma).exp();
                if g > 0.01 {
                    c.put(px, py, halo, g);
                }
            }
        }
    }
}

/// Style 0: spectrum bars growing from the baseline.
fn draw_spectrum(c: &mut Canvas, x0: f32, top: f32, bottom: f32, bars: &[f32; BARS]) {
    let span = bottom - top;
    for i in 0..BARS {
        let b = bars[i].clamp(0.0, 1.0);
        let rgb = ramp(i as f32 / (BARS - 1) as f32);
        let xa = x0 + i as f32 * (BAR_W + BAR_GAP) as f32;
        let xb = xa + BAR_W as f32;
        let h = 2.4 + b * (span - 2.4);
        glow_bar(c, xa, bottom - h, xb, bottom, 1.15, rgb, 0.45 + 0.55 * b, false, 0.0);
    }
}

/// Style 1: LED level meters — each band is a column of small rounded segments; the topmost
/// segment fades with the sub-segment part of the level, so columns grow smoothly.
fn draw_segments(c: &mut Canvas, x0: f32, top: f32, bottom: f32, bars: &[f32; BARS]) {
    let s = c.s;
    const N: usize = 6;
    const SEG_H: f32 = 2.0;
    const GAP: f32 = 1.5;
    let span = (bottom - top) - (0.5); // 19.5 px of stack inside the 20 px slot
    let unit = span / (N as f32 * SEG_H + (N as f32 - 1.0) * GAP);
    let seg_h = SEG_H * unit;
    let gap = GAP * unit;
    let pitch = seg_h + gap;
    let sigma = 1.0 * s;
    let dim = [48.0f32, 58.0, 72.0];
    for i in 0..BARS {
        let xa = x0 + i as f32 * (BAR_W + BAR_GAP) as f32;
        let xb = xa + BAR_W as f32;
        let b = bars[i].clamp(0.0, 1.0);
        let fill = b * (N as f32 * pitch - gap);
        let band_t = i as f32 / (BARS - 1) as f32;
        for k in 0..N {
            let y1 = bottom - k as f32 * pitch;
            let y0 = y1 - seg_h;
            let lvl = k as f32 / (N - 1) as f32;
            // sub-segment fade: 0 when the level is below this segment, 1 when it fills it
            let lit = ((fill - k as f32 * pitch) / seg_h).clamp(0.0, 1.0);
            let rgb = ramp(band_t * 0.66 + lvl * 0.34);
            let on = shade(rgb, 0.78 + 0.26 * lvl, 0.26 * lvl * lvl);
            let mix = |d: f32, v: u8| (d + (v as f32 - d) * lit).round() as u8;
            let col = alpha(
                Col::rgb(mix(dim[0], on.r), mix(dim[1], on.g), mix(dim[2], on.b)),
                0.58 + 0.42 * lit,
            );
            let halo = alpha(on, 0.30 * lit * (0.4 + 0.6 * lvl));
            let m = 2.4f32;
            let px0 = ((xa - m) * s).floor() as i32;
            let px1 = ((xb + m) * s).ceil() as i32 + 1;
            let py0 = ((y0 - m) * s).floor() as i32;
            let py1 = ((y1 + m) * s).ceil() as i32 + 1;
            let (sx0, sy0, sx1, sy1, r) = (xa * s, y0 * s, xb * s, y1 * s, 0.75 * s);
            for py in py0..py1 {
                let yc = py as f32 + 0.5;
                for px in px0..px1 {
                    let xc = px as f32 + 0.5;
                    let d = round_rect_sdf(xc, yc, sx0, sy0, sx1, sy1, r);
                    if d <= 0.5 {
                        c.put(px, py, col, aa(d));
                    } else if lit > 0.01 {
                        let g = (-d / sigma).exp();
                        if g > 0.01 {
                            c.put(px, py, halo, g);
                        }
                    }
                }
            }
        }
    }
}

/// Style 2: symmetric bars growing out of the centre line, bright tips.
fn draw_mirror(c: &mut Canvas, x0: f32, top: f32, bottom: f32, bars: &[f32; BARS]) {
    let cy = (top + bottom) * 0.5;
    let half_max = (bottom - top) * 0.5 - 0.6;
    for i in 0..BARS {
        let b = bars[i].clamp(0.0, 1.0);
        let rgb = ramp(i as f32 / (BARS - 1) as f32);
        let xa = x0 + i as f32 * (BAR_W + BAR_GAP) as f32;
        let xb = xa + BAR_W as f32;
        let h = 1.3 + b * (half_max - 1.3);
        glow_bar(c, xa, cy - h, xb, cy + h, 1.1, rgb, 0.45 + 0.55 * b, true, cy);
    }
}

/// Catmull-Rom through the band levels at logical x (band i sits at x0 + i*step + BAR_W/2).
fn wave_level(x: f32, x0: f32, bars: &[f32; BARS]) -> f32 {
    let step = (BAR_W + BAR_GAP) as f32;
    let u = (x - (x0 + BAR_W as f32 * 0.5)) / step;
    let i = u.floor() as i32;
    let t = u - i as f32;
    let get = |k: i32| bars[k.clamp(0, BARS as i32 - 1) as usize].clamp(0.0, 1.0);
    let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
    let v = 0.5
        * ((2.0 * p1)
            + (-p0 + p2) * t
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
            + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t);
    v.clamp(0.0, 1.0)
}

/// Style 3: a smooth curve through the band levels — translucent gradient fill under it,
/// a bright anti-aliased stroke on top and a glow around the stroke.
fn draw_wave(c: &mut Canvas, x0: f32, top: f32, bottom: f32, bars: &[f32; BARS]) {
    let s = c.s;
    let amp = bottom - top - 3.2;
    let base = bottom - 1.6;
    let sigma = 1.1 * s;
    let px0 = ((x0 - 1.0) * s).floor() as i32;
    let px1 = ((x0 + VIZ_W as f32 + 1.0) * s).ceil() as i32;
    let py0 = ((top - 5.0) * s).floor() as i32;
    let py1 = ((bottom + 4.0) * s).ceil() as i32;
    for px in px0..px1 {
        let xl = (px as f32 + 0.5) / s;
        let lvl = wave_level(xl, x0, bars);
        let ycur = base - lvl * amp;
        let u = ((xl - x0) / VIZ_W as f32).clamp(0.0, 1.0);
        let rgb = ramp(u);
        let stroke = shade(rgb, 0.98, 0.40);
        let halo = alpha(shade(rgb, 1.0, 0.10), 0.30 * (0.28 + 0.72 * lvl));
        for py in py0..py1 {
            let yl = (py as f32 + 0.5) / s;
            if yl > ycur {
                let cov = aa((ycur - yl) * s) * aa((yl - bottom) * s);
                if cov > 0.0 {
                    let depth = ((yl - ycur) / (bottom - ycur).max(1.0)).clamp(0.0, 1.0);
                    let a = (1.0 - depth).powf(1.5) * 0.62 * (0.28 + 0.72 * lvl) + 0.03;
                    let col = alpha(shade(rgb, 0.62 + 0.38 * (1.0 - depth), 0.04), a);
                    c.put(px, py, col, cov);
                }
            }
            let ds = (yl - ycur).abs() * s - 0.75 * s;
            if ds <= 0.5 {
                c.put(px, py, stroke, aa(ds));
            } else {
                let g = (-ds / sigma).exp();
                if g > 0.01 {
                    c.put(px, py, halo, g);
                }
            }
        }
    }
}

/// Draws the visualizer into the reserved slot (call after the base pill is rendered).
pub fn draw_viz(c: &mut Canvas, layout: &PillLayout, bars: &[f32; BARS], style: usize) {
    if !layout.has_viz {
        return;
    }
    let top = (PILL_H - VIZ_H) as f32 * 0.5;
    let bottom = top + VIZ_H as f32;
    let x0 = layout.viz_x as f32;
    match style % VIZ_STYLES {
        0 => draw_spectrum(c, x0, top, bottom, bars),
        1 => draw_segments(c, x0, top, bottom, bars),
        2 => draw_mirror(c, x0, top, bottom, bars),
        _ => draw_wave(c, x0, top, bottom, bars),
    }
}
