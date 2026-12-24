//! 从 `core` 拆出：`draw_dock_lights`、`draw_damage_and_centers`。

use super::*;

pub(in super::super) fn draw_dock_lights(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
) -> Option<Rect> {
    if !model.dock.any() {
        return None;
    }
    let t = *out.look.tokens();
    let items = [
        (
            model.dock.loads,
            &model.labels.dock_loads,
            t.func_logistics.fg,
        ),
        (
            model.dock.unloads,
            &model.labels.dock_unloads,
            t.func_logistics.fg,
        ),
        (model.dock.fills, &model.labels.dock_fills, t.func_fluid.fg),
        (
            model.dock.drains,
            &model.labels.dock_drains,
            t.func_fluid.fg,
        ),
        (model.dock.power, &model.labels.dock_power, t.func_power.fg),
    ];
    let dock_rect = Rect::new(
        screen.x + (screen.w - 196.0) * 0.5,
        y_cursor - 20.0,
        196.0,
        20.0,
    );
    hud_chip(out, dock_rect, None);
    let seg_w = dock_rect.w / 5.0;
    for (i, (on, label, color)) in items.into_iter().enumerate() {
        let x = dock_rect.x + seg_w * i as f32;
        let dot = if on {
            color
        } else {
            t.text_disabled.with_alpha(90)
        };
        out.fill_rounded(
            Rect::new(x + 6.0, dock_rect.y + 7.0, 6.0, 6.0),
            Radius::R4.corners(),
            dot,
        );
        out.styled_text(
            x + 15.0,
            dock_rect.y + 4.0,
            label,
            FONT_MICRO,
            FontStyle::Semibold,
            Some(seg_w - 16.0),
            if on { t.text_primary } else { t.text_disabled },
            Align::Left,
        );
    }
    Some(dock_rect)
}

pub(in super::super) fn draw_damage_and_centers(
    out: &mut DrawList,
    screen: Rect,
    hotbar_top: f32,
    model: &VehicleHudModel,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    let t = *out.look.tokens();
    if model.tel.hull_damaged {
        let dmg = Rect::new(
            screen.x + (screen.w - 110.0) * 0.5,
            screen.y + 62.0,
            110.0,
            22.0,
        );
        let alpha = pulse_alpha(model, 240, 120);
        hud_chip(out, dmg, Some(t.func_danger.fg.with_alpha(alpha)));
        out.styled_text(
            dmg.x + dmg.w * 0.5,
            dmg.y + 4.0,
            &model.labels.hull_warn,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(dmg.w - 10.0),
            t.func_danger.fg.with_alpha(alpha),
            Align::Center,
        );
        rects.push(dmg);
    }
    let chip = center_chip_rect(screen, hotbar_top);
    hud_chip(out, chip, model.centers_on.then_some(t.accent_primary.fg));
    let mut cx = chip.x + 6.0;
    let step = (chip.w - 42.0) / CENTER_LEGEND.len() as f32;
    for (name, hex) in CENTER_LEGEND {
        let c = Color::rgb(hex).with_alpha(if model.centers_on { 255 } else { 110 });
        out.fill_rounded(
            Rect::new(cx, chip.y + 8.0, 6.0, 6.0),
            Radius::R4.corners(),
            c,
        );
        out.styled_text(
            cx + 8.0,
            chip.y + 5.0,
            name,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(step - 6.0),
            if model.centers_on {
                t.text_primary
            } else {
                t.text_disabled
            },
            Align::Left,
        );
        cx += step;
    }
    out.styled_text(
        chip.right() - 6.0,
        chip.y + 5.0,
        &model.labels.centers_title,
        FONT_MICRO,
        FontStyle::Semibold,
        Some(38.0),
        if model.centers_on {
            t.accent_primary.fg
        } else {
            t.text_secondary
        },
        Align::Right,
    );
    rects.push(chip);
    rects
}
