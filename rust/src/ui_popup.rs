//! Context menu: geometry + rendering. (The old volume flyout now lives in ui_mixer.rs.)

use crate::icons::draw_icon;
use crate::render::*;

pub const MENU_W: i32 = 230;
pub const ROW_H: i32 = 24;
pub const SEP_H: i32 = 7;
pub const MENU_PAD: i32 = 4;

#[derive(Clone)]
pub struct MenuRow {
    pub text: String,
    pub checked: Option<bool>,
    pub sep: bool,
}

impl MenuRow {
    pub fn item(text: &str, checked: Option<bool>) -> Self {
        Self { text: text.to_string(), checked, sep: false }
    }
    pub fn sep() -> Self {
        Self { text: String::new(), checked: None, sep: true }
    }
}

pub struct MenuLayout {
    pub height: i32,
    pub rows: Vec<(i32, i32)>, // top, bottom for each row
}

pub fn menu_layout(rows: &[MenuRow]) -> MenuLayout {
    let mut y = MENU_PAD;
    let mut spans = Vec::with_capacity(rows.len());
    for r in rows {
        let h = if r.sep { SEP_H } else { ROW_H };
        spans.push((y, y + h));
        y += h;
    }
    y += MENU_PAD;
    MenuLayout { height: y, rows: spans }
}

pub fn menu_rows(settings: &crate::config::Settings) -> Vec<MenuRow> {
    vec![
        MenuRow::item("Show track title", Some(settings.show_title)),
        MenuRow::item("Show volume button", Some(settings.show_volume)),
        MenuRow::item("Show visualizer", Some(settings.show_viz)),
        MenuRow::item("Hide when nothing is playing", Some(settings.hide_when_idle)),
        MenuRow::item("Prefer music apps", Some(settings.prefer_music_apps)),
        MenuRow::item(&format!("Mixer opacity: {}%", settings.mixer_opacity), None),
        MenuRow::item("Start with Windows", Some(crate::config::autostart_enabled())),
        MenuRow::sep(),
        MenuRow::item("Reset position", None),
        MenuRow::item("Hide for now", None),
        MenuRow::sep(),
        MenuRow::item("Exit", None),
    ]
}

pub fn render_menu(rows: &[MenuRow], hover: i32) -> (Canvas, MenuLayout) {
    let layout = menu_layout(rows);
    let mut c = Canvas::new(MENU_W, layout.height);
    let w = MENU_W as f32;
    let h = layout.height as f32;
    c.fill_round_rect(0.5, 0.5, w - 0.5, h - 0.5, 6.0, Col::rgb(64, 66, 68));
    c.fill_round_rect(1.5, 1.5, w - 1.5, h - 1.5, 5.0, Col::rgb(21, 22, 24));

    for (i, row) in rows.iter().enumerate() {
        let (top, bottom) = layout.rows[i];
        if row.sep {
            let sep_col = Col::rgb(52, 54, 57);
            c.fill_rect(12, (top + bottom) / 2, MENU_W - 12, (top + bottom) / 2 + 1, sep_col);
            continue;
        }
        if hover == i as i32 {
            c.fill_round_rect(4.0, top as f32 + 1.0, w - 4.0, bottom as f32 - 1.0, 4.0, Col::rgb(44, 46, 49));
        }
        // check mark column
        if row.checked == Some(true) {
            let (cx, cy) = (10 + (16 - 12) / 2, top + (ROW_H - 12) / 2);
            draw_icon(&mut c, "check", cx, cy, 12, Col::rgb(76, 194, 255));
        }
        let m = text_mask(&row.text, FONT_UI, 12.0, false);
        let ty = top + (ROW_H - m.h) / 2;
        c.draw_mask(&m, 32, ty, Col::rgb(230, 237, 239));
    }

    (c, layout)
}
