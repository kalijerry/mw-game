//! 小地图的边框、四个方位字和区块网格。全部用线条现画。

use super::map_view::MapView;
use super::theme_bridge::{semibold_font, HudPalette};
use egui::{Align2, Color32, Painter, Pos2, Shape, Stroke};
use mw_ui::i18n::tr;
use mw_ui::skin::Look;
use std::f32::consts::FRAC_PI_2;

/// 一个区块几格。
const CHUNK: f64 = 16.;

/// 外黑、中灰、内亮的三层立体边；「玻璃」外观改成深色宽边加一道亮线。
pub(super) fn frame(p: &Painter, view: &MapView, pal: &HudPalette) {
    let line = view.outline();
    if pal.look == Look::Glass {
        for (width, color) in [
            (7.0_f32, pal.surface_hud),
            (1.0, Color32::from_white_alpha(70)),
        ] {
            p.add(Shape::closed_line(line.clone(), Stroke::new(width, color)));
        }
        return;
    }
    for (width, color) in [
        (6.0_f32, Color32::from_rgb(12, 12, 14)),
        (3.5, Color32::from_rgb(118, 122, 130)),
        (1.0, Color32::from_rgb(205, 208, 214)),
    ] {
        p.add(Shape::closed_line(line.clone(), Stroke::new(width, color)));
    }
}

/// 北、东、南、西压在边框上，地图转时跟着转。
pub(super) fn compass(p: &Painter, view: &MapView, pal: &HudPalette) {
    let font = semibold_font(p.ctx(), 13.);
    let keys = ["north", "east", "south", "west"];
    for (i, key) in keys.iter().enumerate() {
        let at = view.edge(view.heading(i as f32 * FRAC_PI_2));
        let text = tr(&format!("desk.map.{key}"));
        for shadow in [egui::vec2(1., 1.), egui::vec2(-1., -1.)] {
            p.text(
                at + shadow,
                Align2::CENTER_CENTER,
                &text,
                font.clone(),
                Color32::BLACK,
            );
        }
        let color = if i == 0 { pal.accent } else { Color32::WHITE };
        p.text(at, Align2::CENTER_CENTER, &text, font.clone(), color);
    }
}

/// 每 16 格一道线。
pub(super) fn grid(p: &Painter, view: &MapView) {
    let stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(48));
    // 取整张图的宽度，转到哪个角度都盖得住。
    let reach = f64::from(view.rect.width() / view.per_block);
    let (cx, cz) = view.center;
    let lines = |c: f64| {
        let first = ((c - reach) / CHUNK).ceil() as i64;
        let last = ((c + reach) / CHUNK).floor() as i64;
        (first..=last).map(|k| k as f64 * CHUNK)
    };
    let draw = |a: Pos2, b: Pos2| {
        if let Some(seg) = view.clip(a, b) {
            p.line_segment(seg, stroke);
        }
    };
    for x in lines(cx) {
        draw(view.place(x, cz - reach), view.place(x, cz + reach));
    }
    for z in lines(cz) {
        draw(view.place(cx - reach, z), view.place(cx + reach, z));
    }
}
