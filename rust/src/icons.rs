//! Original icon set (24-unit grid, drawn as SVG in Inkscape, exported at 48 px).
//! Every icon is embedded as a PNG coverage mask and sampled down to the requested size.

use crate::render::{Canvas, Col};
use std::cell::RefCell;
use std::collections::HashMap;

const ICONS: &[(&str, &[u8])] = &[
    ("prev", include_bytes!("../assets/icons/prev.png")),
    ("next", include_bytes!("../assets/icons/next.png")),
    ("play", include_bytes!("../assets/icons/play.png")),
    ("pause", include_bytes!("../assets/icons/pause.png")),
    ("volume", include_bytes!("../assets/icons/volume.png")),
    ("mute", include_bytes!("../assets/icons/mute.png")),
    ("check", include_bytes!("../assets/icons/check.png")),
    ("mixer", include_bytes!("../assets/icons/mixer.png")),
    ("chevron-left", include_bytes!("../assets/icons/chevron-left.png")),
    ("chevron-right", include_bytes!("../assets/icons/chevron-right.png")),
    ("eq", include_bytes!("../assets/icons/eq.png")),
    ("note", include_bytes!("../assets/icons/note.png")),
    ("speaker", include_bytes!("../assets/icons/speaker.png")),
];

const SRC: i32 = 48;

thread_local! {
    static CACHE: RefCell<HashMap<&'static str, Option<Vec<u8>>>> = RefCell::new(HashMap::new());
}

fn alpha_map(name: &str) -> Option<Vec<u8>> {
    let key = ICONS.iter().find(|(n, _)| *n == name)?.0;
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(v) = c.get(key) {
            return v.clone();
        }
        let bytes = ICONS.iter().find(|(n, _)| *n == key).map(|(_, b)| *b)?;
        let map = image::load_from_memory(bytes).ok().map(|img| {
            let rgba = img.to_rgba8();
            let mut out = vec![0u8; (rgba.width() * rgba.height()) as usize];
            for (i, p) in rgba.pixels().enumerate() {
                out[i] = p.0[3];
            }
            // normalise to SRC x SRC if the export size ever changes
            if rgba.width() as i32 == SRC && rgba.height() as i32 == SRC {
                out
            } else {
                resize_alpha(&out, rgba.width() as i32, rgba.height() as i32, SRC, SRC)
            }
        });
        c.insert(key, map.clone());
        map
    })
}

fn resize_alpha(src: &[u8], sw: i32, sh: i32, dw: i32, dh: i32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh) as usize];
    let sx = sw as f32 / dw as f32;
    let sy = sh as f32 / dh as f32;
    for y in 0..dh {
        for x in 0..dw {
            let x0 = (x as f32 * sx) as i32;
            let x1 = (((x + 1) as f32 * sx).ceil() as i32).min(sw).max(x0 + 1);
            let y0 = (y as f32 * sy) as i32;
            let y1 = (((y + 1) as f32 * sy).ceil() as i32).min(sh).max(y0 + 1);
            let mut sum = 0u32;
            let mut n = 0u32;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    sum += src[(yy * sw + xx) as usize] as u32;
                    n += 1;
                }
            }
            out[(y * dw + x) as usize] = (sum / n.max(1)) as u8;
        }
    }
    out
}

/// Draws icon `name` with its top-left at (x, y) into a square of `size` px.
pub fn draw_icon(c: &mut Canvas, name: &str, x: i32, y: i32, size: i32, col: Col) {
    if size <= 0 {
        return;
    }
    let Some(a) = alpha_map(name) else { return };
    // Logical position/size in, physical pixels out (crisper icons on high-DPI displays).
    let ps = ((size as f32 * c.s).round() as i32).max(1);
    let ox = (x as f32 * c.s).round() as i32;
    let oy = (y as f32 * c.s).round() as i32;
    let scale = SRC as f32 / ps as f32;
    for ty in 0..ps {
        for tx in 0..ps {
            let fx0 = tx as f32 * scale;
            let fx1 = (tx + 1) as f32 * scale;
            let fy0 = ty as f32 * scale;
            let fy1 = (ty + 1) as f32 * scale;
            let x0 = fx0.floor() as i32;
            let x1 = (fx1.ceil() as i32).min(SRC).max(x0 + 1);
            let y0 = fy0.floor() as i32;
            let y1 = (fy1.ceil() as i32).min(SRC).max(y0 + 1);
            let mut sum = 0.0f32;
            let mut area = 0.0f32;
            for sy in y0..y1 {
                let oy = (sy as f32 + 1.0).min(fy1) - (sy as f32).max(fy0);
                if oy <= 0.0 {
                    continue;
                }
                for sx in x0..x1 {
                    let ox = (sx as f32 + 1.0).min(fx1) - (sx as f32).max(fx0);
                    if ox <= 0.0 {
                        continue;
                    }
                    let w = ox * oy;
                    sum += a[(sy * SRC + sx) as usize] as f32 * w;
                    area += w;
                }
            }
            if area > 0.0 && sum > 0.0 {
                c.blend_cov(ox + tx, oy + ty, col, sum / area);
            }
        }
    }
}

/// Draws an icon centred inside a rect.
pub fn draw_icon_centered(c: &mut Canvas, name: &str, r: (i32, i32, i32, i32), size: i32, col: Col) {
    draw_icon(c, name, r.0 + (r.2 - size) / 2, r.1 + (r.3 - size) / 2, size, col);
}
