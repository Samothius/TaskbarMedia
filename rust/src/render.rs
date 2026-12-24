//! Software rasterizer + GDI text masks. Everything is drawn into a premultiplied
//! 0xAARRGGBB buffer that is handed to UpdateLayeredWindow. No WPF, no WinForms, no GDI+.

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
pub struct Col {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8, // straight alpha
}

impl Col {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    /// ARGB order: `argb(0xF0, 0x12, 0x13, 0x13)` == #F0121313.
    pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a }
    }
    pub fn with_a(self, a: u8) -> Self {
        Self { a, ..self }
    }
}

// ---- DPI scale -------------------------------------------------------------
// All layout/UI code works in logical pixels (96 dpi). A global scale factor converts to
// physical pixels at draw time; Canvas.w/h and Mask.pw/ph are physical (used by GDI/present
// and hit-testing), while Mask.w/h stay logical so callers can centre text.

use std::sync::atomic::{AtomicU32, Ordering};

static SCALE_BITS: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0f32

pub fn scale() -> f32 {
    f32::from_bits(SCALE_BITS.load(Ordering::Relaxed))
}

pub fn set_scale(s: f32) {
    SCALE_BITS.store(s.clamp(1.0, 4.0).to_bits(), Ordering::Relaxed);
}

/// Rounds a logical length to physical pixels.
pub fn px(v: f32) -> f32 {
    (v * scale()).round()
}

/// Premultiplied 0xAARRGGBB pixels (pointer-size: u32, little-endian BGRA bytes in a DIB).
/// `w`/`h` are PHYSICAL pixel dimensions.
#[derive(Clone)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// Scale used by this canvas (normally the global DPI scale; 1.0 for `new_raw`).
    pub s: f32,
}

impl Canvas {
    /// Logical size in, physical buffer out.
    pub fn new(w: i32, h: i32) -> Self {
        Self::make(w, h, scale())
    }

    /// Unscaled canvas for pixel-exact bitmaps (tray icon, preview sheets).
    pub fn new_raw(w: i32, h: i32) -> Self {
        Self::make(w, h, 1.0)
    }

    fn make(w: i32, h: i32, s: f32) -> Self {
        let pw = ((w as f32 * s).round() as i32).max(1);
        let ph = ((h as f32 * s).round() as i32).max(1);
        Self { w: pw, h: ph, px: vec![0u32; (pw * ph) as usize], s }
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, col: Col, cov: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let sa = (col.a as f32 / 255.0) * cov.clamp(0.0, 1.0);
        if sa <= 0.0 {
            return;
        }
        let i = (y * self.w + x) as usize;
        let dst = self.px[i];
        let da = ((dst >> 24) & 0xFF) as f32 / 255.0;
        let dr = ((dst >> 16) & 0xFF) as f32;
        let dg = ((dst >> 8) & 0xFF) as f32;
        let db = (dst & 0xFF) as f32;
        let sr = col.r as f32 * sa;
        let sg = col.g as f32 * sa;
        let sb = col.b as f32 * sa;
        let r = (sr + dr * (1.0 - sa)).min(255.0) as u32;
        let g = (sg + dg * (1.0 - sa)).min(255.0) as u32;
        let b = (sb + db * (1.0 - sa)).min(255.0) as u32;
        let a = ((sa + da * (1.0 - sa)) * 255.0).round().min(255.0) as u32;
        self.px[i] = (a << 24) | (r << 16) | (g << 8) | b;
    }

    /// Blends a colour at a physical pixel with a 0..1 coverage, no DPI scaling applied.
    /// For custom anti-aliased drawing (the visualizer works in physical pixel space).
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, col: Col, cov: f32) {
        self.blend(x, y, col, cov);
    }

    /// Blends a coverage mask (0..255) of a solid color (used for text/icons).
    #[inline]
    pub fn blend_cov(&mut self, x: i32, y: i32, col: Col, cov: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || cov <= 0.0 {
            return;
        }
        let sa = (cov / 255.0) * (col.a as f32 / 255.0);
        self.blend_raw(x, y, col, sa);
    }

    #[inline]
    fn blend_raw(&mut self, x: i32, y: i32, col: Col, sa: f32) {
        let sa = sa.clamp(0.0, 1.0);
        if sa <= 0.0 {
            return;
        }
        let i = (y * self.w + x) as usize;
        let dst = self.px[i];
        let da = ((dst >> 24) & 0xFF) as f32 / 255.0;
        let dr = ((dst >> 16) & 0xFF) as f32;
        let dg = ((dst >> 8) & 0xFF) as f32;
        let db = (dst & 0xFF) as f32;
        let r = (col.r as f32 * sa + dr * (1.0 - sa)).min(255.0) as u32;
        let g = (col.g as f32 * sa + dg * (1.0 - sa)).min(255.0) as u32;
        let b = (col.b as f32 * sa + db * (1.0 - sa)).min(255.0) as u32;
        let a = ((sa + da * (1.0 - sa)) * 255.0).round().min(255.0) as u32;
        self.px[i] = (a << 24) | (r << 16) | (g << 8) | b;
    }

    /// Box-downsamples by an integer factor (premultiplied average). Supersampled rendering:
    /// draw at `scale() * f` into a normal canvas, then collapse it back to physical pixels.
    pub fn downsample(&self, f: i32) -> Canvas {
        let f = f.max(1);
        let w = (self.w / f).max(1);
        let h = (self.h / f).max(1);
        let mut px = vec![0u32; (w * h) as usize];
        let inv = 1.0 / (f * f) as f32;
        for y in 0..h {
            for x in 0..w {
                let (mut a, mut r, mut g, mut b) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for dy in 0..f {
                    let sy = (y * f + dy).min(self.h - 1);
                    for dx in 0..f {
                        let sx = (x * f + dx).min(self.w - 1);
                        let p = self.px[(sy * self.w + sx) as usize];
                        a += ((p >> 24) & 0xFF) as f32;
                        r += ((p >> 16) & 0xFF) as f32;
                        g += ((p >> 8) & 0xFF) as f32;
                        b += (p & 0xFF) as f32;
                    }
                }
                let q = |v: f32| ((v * inv).min(255.0)).round() as u32;
                px[(y * w + x) as usize] = (q(a) << 24) | (q(r) << 16) | (q(g) << 8) | q(b);
            }
        }
        Canvas { w, h, px, s: self.s / f as f32 }
    }

    pub fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: Col) {
        let s = self.s;
        let x0 = (x0 as f32 * s).round() as i32;
        let y0 = (y0 as f32 * s).round() as i32;
        let x1 = (x1 as f32 * s).round() as i32;
        let y1 = (y1 as f32 * s).round() as i32;
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                self.blend(x, y, col, 1.0);
            }
        }
    }

    /// Anti-aliased rounded rectangle, 4x4 supersampling on the edge pixels only.
    pub fn fill_round_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, col: Col) {
        let s = self.s;
        let x0 = x0 * s;
        let y0 = y0 * s;
        let x1 = x1 * s;
        let y1 = y1 * s;
        let radius = radius * s;
        let cx0 = x0.floor() as i32;
        let cy0 = y0.floor() as i32;
        let cx1 = x1.ceil() as i32;
        let cy1 = y1.ceil() as i32;
        for y in cy0..cy1 {
            let py = y as f32 + 0.5;
            for x in cx0..cx1 {
                let px = x as f32 + 0.5;
                if px < x0 || px > x1 || py < y0 || py > y1 {
                    continue;
                }
                let d = round_rect_sdf(px, py, x0, y0, x1, y1, radius);
                if d <= 0.0 {
                    self.blend(x, y, col, 1.0);
                } else if d < 1.0 {
                    // edge: 4x4 supersample
                    let mut hits = 0.0;
                    for sy in 0..4 {
                        for sx in 0..4 {
                            let qx = x as f32 + (sx as f32 + 0.5) / 4.0;
                            let qy = y as f32 + (sy as f32 + 0.5) / 4.0;
                            if round_rect_sdf(qx, qy, x0, y0, x1, y1, radius) <= 0.0 {
                                hits += 1.0;
                            }
                        }
                    }
                    self.blend(x, y, col, hits / 16.0);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: Col) {
        self.fill_round_rect(cx - r, cy - r, cx + r, cy + r, r, col);
    }

    /// Anti-aliased triangle fill (4x4 supersampling at the edge).
    pub fn fill_triangle(&mut self, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), col: Col) {
        let s = self.s;
        let p0 = (p0.0 * s, p0.1 * s);
        let p1 = (p1.0 * s, p1.1 * s);
        let p2 = (p2.0 * s, p2.1 * s);
        let minx = p0.0.min(p1.0).min(p2.0).floor() as i32;
        let maxx = p0.0.max(p1.0).max(p2.0).ceil() as i32;
        let miny = p0.1.min(p1.1).min(p2.1).floor() as i32;
        let maxy = p0.1.max(p1.1).max(p2.1).ceil() as i32;
        for y in miny..maxy {
            for x in minx..maxx {
                let mut hits = 0.0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        let qx = x as f32 + (sx as f32 + 0.5) / 4.0;
                        let qy = y as f32 + (sy as f32 + 0.5) / 4.0;
                        if in_triangle((qx, qy), p0, p1, p2) {
                            hits += 1.0;
                        }
                    }
                }
                if hits > 0.0 {
                    self.blend(x, y, col, hits / 16.0);
                }
            }
        }
    }

    /// Draws a coverage mask (0..255 = alpha) in `col` at logical (x, y); the mask itself is physical.
    pub fn draw_mask(&mut self, mask: &Mask, x: i32, y: i32, col: Col) {
        let ox = (x as f32 * self.s).round() as i32;
        let oy = (y as f32 * self.s).round() as i32;
        for my in 0..mask.ph {
            for mx in 0..mask.pw {
                let cov = mask.data[(my * mask.pw + mx) as usize] as f32;
                if cov > 0.0 {
                    self.blend_cov(ox + mx, oy + my, col, cov);
                }
            }
        }
    }

    /// Draws an RGBA image (straight alpha) at logical (x, y), scaled by the canvas scale,
    /// optionally with rounded corners (logical radius).
    pub fn draw_image(&mut self, img: &ImageRgba, x: i32, y: i32, radius: f32) {
        let s = self.s;
        let dw = ((img.w as f32 * s).round() as i32).max(1);
        let dh = ((img.h as f32 * s).round() as i32).max(1);
        let ox = (x as f32 * s).round() as i32;
        let oy = (y as f32 * s).round() as i32;
        let r = radius * s;
        for dy in 0..dh {
            let fy = ((dy as f32 + 0.5) / s - 0.5).clamp(0.0, (img.h - 1) as f32);
            let y0 = fy.floor() as i32;
            let y1 = (y0 + 1).min(img.h - 1);
            let ty = fy - y0 as f32;
            for dx in 0..dw {
                let mut cov = 1.0;
                if r > 0.0 {
                    let d = round_rect_sdf(dx as f32 + 0.5, dy as f32 + 0.5, 0.0, 0.0, dw as f32, dh as f32, r);
                    if d > 0.0 {
                        cov = (1.0 - d).clamp(0.0, 1.0);
                    }
                    if cov <= 0.0 {
                        continue;
                    }
                }
                let fx = ((dx as f32 + 0.5) / s - 0.5).clamp(0.0, (img.w - 1) as f32);
                let x0 = fx.floor() as i32;
                let x1 = (x0 + 1).min(img.w - 1);
                let tx = fx - x0 as f32;
                let p00 = img.px[(y0 * img.w + x0) as usize];
                let p01 = img.px[(y0 * img.w + x1) as usize];
                let p10 = img.px[(y1 * img.w + x0) as usize];
                let p11 = img.px[(y1 * img.w + x1) as usize];
                let mut ch = [0u8; 4];
                for k in 0..4 {
                    let top = p00[k] as f32 * (1.0 - tx) + p01[k] as f32 * tx;
                    let bot = p10[k] as f32 * (1.0 - tx) + p11[k] as f32 * tx;
                    ch[k] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
                }
                let sa = ch[3] as f32 / 255.0;
                if sa <= 0.0 {
                    continue;
                }
                let col = Col::argb(ch[3], ch[0], ch[1], ch[2]);
                self.blend(ox + dx, oy + dy, col, cov);
            }
        }
    }
}

fn in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let s = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1);
    let d1 = s(p, a, b);
    let d2 = s(p, b, c);
    let d3 = s(p, c, a);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Signed distance (px) to a rounded rectangle: negative inside, positive outside.
pub fn round_rect_sdf(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5 - r;
    let hy = (y1 - y0) * 0.5 - r;
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    let outside = (ox * ox + oy * oy).sqrt();
    let inside = dx.max(dy).min(0.0);
    outside + inside - r
}

#[derive(Clone)]
pub struct ImageRgba {
    pub w: i32,
    pub h: i32,
    pub px: Vec<[u8; 4]>,
}

/// 8-bit coverage mask from GDI text rasterization.
/// `w`/`h` are logical size (for layout/centring); `pw`/`ph` are the physical data dimensions.
pub struct Mask {
    pub w: i32,
    pub h: i32,
    pub pw: i32,
    pub ph: i32,
    pub data: Vec<u8>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

unsafe fn make_font(px: f32, font: &str, bold: bool) -> HFONT {
    let lf = LOGFONTW {
        lfHeight: -(px.round() as i32),
        lfWeight: if bold { 700 } else { 400 },
        lfCharSet: DEFAULT_CHARSET,
        lfQuality: ANTIALIASED_QUALITY,
        lfFaceName: {
            let mut f = [0u16; 32];
            let w = wide(font);
            for (i, ch) in w.into_iter().take(31).enumerate() {
                f[i] = ch;
            }
            f
        },
        ..Default::default()
    };
    CreateFontIndirectW(&lf)
}

/// Measures text with GDI using the given font.
pub fn measure_text(text: &str, font: &str, px: f32, bold: bool) -> (i32, i32) {
    if text.is_empty() {
        return (0, 0);
    }
    let s = scale();
    unsafe {
        let dc = CreateCompatibleDC(None);
        let f = make_font(px * s, font, bold);
        let old = SelectObject(dc, f.into());
        let w = wide(text);
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &w, &mut sz);
        SelectObject(dc, old);
        let _ = DeleteObject(f.into());
        let _ = DeleteDC(dc);
        (((sz.cx as f32) / s).round() as i32, ((sz.cy as f32) / s).round() as i32)
    }
}

/// Renders text into an 8-bit coverage mask (grayscale AA, no ClearType).
pub fn text_mask(text: &str, font: &str, px: f32, bold: bool) -> Mask {
    if text.is_empty() {
        return Mask { w: 0, h: 0, pw: 0, ph: 0, data: Vec::new() };
    }
    let s = scale();
    unsafe {
        let dc = CreateCompatibleDC(None);
        let f = make_font(px * s, font, bold);
        let old = SelectObject(dc, f.into());

        let w = wide(text);
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &w, &mut sz);
        let cw = (sz.cx + 2).max(2);
        let ch = (sz.cy + 2).max(2);

        // top-down 32bpp DIB
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cw,
                biHeight: -ch,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(_) => {
                SelectObject(dc, old);
                let _ = DeleteObject(f.into());
                let _ = DeleteDC(dc);
                return Mask { w: 0, h: 0, pw: 0, ph: 0, data: Vec::new() };
            }
        };
        let oldbmp = SelectObject(dc, bmp.into());
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let mut rc = RECT { left: 1, top: 1, right: cw, bottom: ch };
        let mut w2 = w.clone();
        let _ = DrawTextW(dc, &mut w2, &mut rc, DT_SINGLELINE | DT_NOCLIP | DT_NOPREFIX | DT_LEFT | DT_TOP);

        let mut data = vec![0u8; (cw * ch) as usize];
        if !bits.is_null() {
            let src = std::slice::from_raw_parts(bits as *const u32, (cw * ch) as usize);
            for (i, px) in src.iter().enumerate() {
                // red channel = coverage (white text on black)
                data[i] = ((px >> 16) & 0xFF) as u8;
            }
        }

        SelectObject(dc, oldbmp);
        let _ = DeleteObject(bmp.into());
        SelectObject(dc, old);
        let _ = DeleteObject(f.into());
        let _ = DeleteDC(dc);

        // trim fully empty right/bottom columns to keep the blit cheap
        let mut maxx = 0i32;
        let mut maxy = 0i32;
        for y in 0..ch {
            for x in 0..cw {
                if data[(y * cw + x) as usize] > 0 {
                    maxx = maxx.max(x + 1);
                    maxy = maxy.max(y + 1);
                }
            }
        }
        let mw = maxx.max(1);
        let mh = maxy.max(1);
        let mut cropped = vec![0u8; (mw * mh) as usize];
        for y in 0..mh {
            for x in 0..mw {
                cropped[(y * mw + x) as usize] = data[(y * cw + x) as usize];
            }
        }
        let lw = ((mw as f32) / s).ceil() as i32;
        let lh = ((mh as f32) / s).ceil() as i32;
        Mask { w: lw, h: lh, pw: mw, ph: mh, data: cropped }
    }
}

/// Truncates text with an ellipsis so it fits in max_width pixels.
pub fn fit_text(text: &str, font: &str, px: f32, bold: bool, max_width: i32) -> String {
    let (w, _) = measure_text(text, font, px, bold);
    if w <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        let (mw, _) = measure_text(&s, font, px, bold);
        if mw <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

pub const FONT_UI: &str = "Inter TBM Medium";
pub const FONT_SEMI: &str = "Inter TBM Semi";

const FONT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Registers the embedded Inter subset (Medium + SemiBold) as process-private fonts.
pub fn init_fonts() {
    unsafe {
        let mut n = 0u32;
        let h1 = AddFontMemResourceEx(FONT_MEDIUM.as_ptr() as *const std::ffi::c_void, FONT_MEDIUM.len() as u32, None, &n);
        let h2 = AddFontMemResourceEx(FONT_BOLD.as_ptr() as *const std::ffi::c_void, FONT_BOLD.len() as u32, None, &n);
        let _ = (h1, h2);
    }
}
