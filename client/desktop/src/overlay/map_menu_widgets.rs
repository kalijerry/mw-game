//! 右键菜单用的几样小件：斜面、菜单行、标题和列表行。

use super::map_menu::{Act, Page};
use super::map_waypoints::mark_color;
use super::theme_bridge::HudPalette;
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Sense, Ui};
use mw_mod_waypoints::Mark;
use mw_ui::draw::Color;
use mw_ui::pixel::{Bevel, ART, RAISED, SUNKEN};
use mw_ui::skin::INK;
use std::collections::BTreeSet;

pub(super) const ROW: f32 = 22.;

pub(super) fn c32(c: Color) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// 一圈斜面：上、左受光，下、右背光。
pub(super) fn bevel(ui: &Ui, r: Rect, style: Bevel) {
    let p = ui.painter();
    p.rect_filled(r, 0., c32(style.outline));
    let r = r.shrink(ART);
    p.rect_filled(r, 0., c32(style.shade));
    let lit = Rect::from_min_max(r.min, r.max - egui::vec2(ART, ART));
    p.rect_filled(lit, 0., c32(style.light));
    p.rect_filled(r.shrink(ART), 0., c32(style.fill));
}

pub(super) fn row_rect(ui: &mut Ui, sense: Sense) -> (Rect, Response) {
    ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), sense)
}

pub(super) fn text(ui: &Ui, at: Pos2, align: Align2, s: &str, color: Color32) {
    ui.painter()
        .text(at, align, s, FontId::proportional(13.), color);
}

/// 一行菜单项；灰掉的点不动。
pub(super) fn item(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (r, resp) = row_rect(ui, sense);
    let hot = enabled && resp.hovered();
    if hot {
        ui.painter().rect_filled(r, 0., c32(SUNKEN.fill));
    }
    let ink = if !enabled {
        c32(SUNKEN.fill)
    } else if hot {
        Color32::WHITE
    } else {
        c32(INK)
    };
    let at = Pos2::new(r.left() + 6., r.center().y);
    text(ui, at, Align2::LEFT_CENTER, label, ink);
    resp.clicked()
}

pub(super) fn title(ui: &mut Ui, main: &str, sub: &str) {
    let (r, _) = row_rect(ui, Sense::hover());
    let at = Pos2::new(r.left() + 6., r.center().y);
    text(ui, at, Align2::LEFT_CENTER, main, c32(INK));
    if !sub.is_empty() {
        let at = Pos2::new(r.right() - 6., r.center().y);
        text(ui, at, Align2::RIGHT_CENTER, sub, c32(SUNKEN.light));
    }
    ui.painter()
        .hline(r.x_range(), r.bottom(), (1., c32(RAISED.shade)));
}

/// 列表的一行：左边勾选框，右边点名字进这个路标的菜单。
pub(super) fn list_row(
    ui: &mut Ui,
    m: &Mark,
    picked: &mut BTreeSet<String>,
    pal: &HudPalette,
    acts: &mut Vec<Act>,
) {
    let (r, resp) = row_rect(ui, Sense::click());
    let check = Rect::from_center_size(
        Pos2::new(r.left() + 11., r.center().y),
        egui::vec2(14., 14.),
    );
    if resp.hovered() {
        ui.painter().rect_filled(r, 0., c32(SUNKEN.fill));
    }
    bevel(ui, check.expand(2.), SUNKEN);
    if picked.contains(&m.name) {
        ui.painter().rect_filled(check.shrink(3.), 0., c32(INK));
    }
    let dot = Pos2::new(r.left() + 28., r.center().y);
    let fill = mark_color(m.color, m.death, pal);
    if m.death {
        super::map_draw::death_marker(ui.painter(), dot, fill);
    } else if !m.global {
        super::map_draw::local_marker(ui.painter(), dot, fill);
    } else {
        ui.painter().circle_filled(dot, 4., fill);
    }
    let ink = if m.enabled { INK } else { SUNKEN.light };
    let at = Pos2::new(r.left() + 38., r.center().y);
    text(ui, at, Align2::LEFT_CENTER, &m.name, c32(ink));
    if resp.clicked() {
        let on_check = resp
            .interact_pointer_pos()
            .is_some_and(|p| p.x <= r.left() + 22.);
        if !on_check {
            acts.push(Act::Show(Page::Point(m.name.clone())));
        } else if !picked.remove(&m.name) {
            picked.insert(m.name.clone());
        }
    }
}
