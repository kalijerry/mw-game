//! 陆地载具平视仪表：紧凑牵引/刹车状态灯、质量与涉水排水芯片。
use super::{hud_chip, VehicleHudModel};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::{Radius, FONT_MICRO};

pub(super) fn draw_car(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    let t = *out.look.tokens();
    let tel = &model.tel;

    let moving = model.speed > 0.3;
    let w = 216.0_f32.min((screen.w - 32.0).max(120.0));
    let card = Rect::new(screen.x + (screen.w - w) * 0.5, y_cursor - 20.0, w, 20.0);
    hud_chip(out, card, None);
    let lamp = if moving {
        t.func_logistics.fg
    } else {
        t.func_power.fg
    };
    out.fill_rounded(
        Rect::new(card.x + 8.0, card.y + 7.0, 6.0, 6.0),
        Radius::R4.corners(),
        lamp,
    );
    let label = if moving {
        &model.labels.traction_ok
    } else {
        &model.labels.brake_idle
    };
    out.styled_text(
        card.x + 18.0,
        card.y + 4.0,
        label,
        FONT_MICRO,
        FontStyle::Semibold,
        Some(68.0),
        lamp,
        Align::Left,
    );
    let mut info = Vec::new();
    if let Some(m) = tel.mass {
        info.push(format!("{m:.0}t"));
    }
    if let Some(disp) = tel.displacement.filter(|&d| d > 0.1) {
        info.push(format!("{} {disp:.1}", model.labels.wet_label));
    } else if let Some(drag) = tel.drag {
        info.push(format!("D {drag:.0}"));
    }
    if !info.is_empty() {
        out.styled_text(
            card.right() - 8.0,
            card.y + 4.0,
            info.join(" · "),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(120.0),
            t.text_secondary,
            Align::Right,
        );
    }
    rects.push(card);
    rects
}
