//! 公共驾驶舱核心条（速度/功率条、五枚对接指示灯、键帽提示、受损芯片与五大物理中心图例）。
use super::{cockpit_chip, draw_bar, hud_chip, pulse_alpha, VehicleHudModel, CENTER_LEGEND};
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::keybinds::gamepad::PadButton;
use crate::keybinds::pad_adapter::InputPromptMode;
use crate::measure::TextMeasure;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_keycap, draw_pad_badge};
mod draw_dock_lights_ops;
pub(super) use draw_dock_lights_ops::draw_damage_and_centers;
pub(super) use draw_dock_lights_ops::draw_dock_lights;

/// 返回五大物理中心快捷切换芯片的逻辑矩形（用于桌面端点击命中检测）。
#[must_use]
pub fn center_chip_rect(screen: Rect, hotbar_top: f32) -> Rect {
    let w = 186.0_f32.min((screen.w - 24.0).max(110.0));
    let h = 22.0;
    Rect::new(
        screen.right() - w - 12.0,
        (hotbar_top - h - 10.0).max(12.0),
        w,
        h,
    )
}

pub(super) fn draw_key_strip(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
    measure: &dyn TextMeasure,
) -> Option<Rect> {
    if !model.show_key_prompts || model.key_prompts.is_empty() {
        return None;
    }
    let t = *out.look.tokens();
    let row_h = 24.0;
    let strip_y = y_cursor - row_h;
    let gap = 10.0;
    let mut total_w = 12.0;
    for kp in &model.key_prompts {
        total_w += (measure.width(&kp.key, FontStyle::Semibold, FONT_CAPTION) + 12.0).max(22.0)
            + 5.0
            + measure.width(&kp.label, FontStyle::Regular, FONT_CAPTION)
            + gap;
    }
    let strip_w = total_w.min((screen.w - 24.0).max(80.0));
    let strip = Rect::new(
        screen.x + (screen.w - strip_w) * 0.5,
        strip_y,
        strip_w,
        row_h,
    );
    hud_chip(out, strip, None);
    let mut x = strip.x + 8.0;
    for kp in &model.key_prompts {
        let badge = match model.input_mode {
            InputPromptMode::KeyboardMouse => draw_keycap(out, x, strip_y + 2.0, &kp.key, measure),
            InputPromptMode::Gamepad => {
                draw_pad_badge(out, x, strip_y + 2.0, PadButton::South, measure)
            }
        };
        x = badge.right() + 5.0;
        let lw = measure.width(&kp.label, FontStyle::Regular, FONT_CAPTION);
        out.styled_text(
            x,
            strip_y + 5.0,
            &kp.label,
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            t.text_secondary,
            Align::Left,
        );
        x += lw + gap;
        if x > strip.right() - 8.0 {
            break;
        }
    }
    Some(strip)
}

pub(super) fn draw_speed_power(
    out: &mut DrawList,
    screen: Rect,
    y_cursor: f32,
    model: &VehicleHudModel,
) -> Rect {
    let t = *out.look.tokens();
    let core_w = 216.0_f32.min((screen.w - 32.0).max(120.0));
    let core_h = if model.power_pct.is_some() {
        40.0
    } else {
        26.0
    };
    let core = Rect::new(
        screen.x + (screen.w - core_w) * 0.5,
        y_cursor - core_h,
        core_w,
        core_h,
    );
    let low_power = model.power_pct.is_some_and(|p| p < 100);
    let pwr_border = low_power.then(|| t.func_power.fg.with_alpha(pulse_alpha(model, 220, 95)));
    cockpit_chip(out, core, pwr_border);
    let spd_txt = format!("{:.0}", model.speed.max(0.0));
    out.styled_text(
        core.x + 10.0,
        core.y + 4.0,
        &spd_txt,
        FONT_TITLE,
        FontStyle::MonoNumeric,
        Some(48.0),
        t.text_primary,
        Align::Left,
    );
    out.styled_text(
        core.x + 56.0,
        core.y + 8.0,
        &model.labels.speed_unit,
        FONT_MICRO,
        FontStyle::Regular,
        Some(40.0),
        t.text_secondary,
        Align::Left,
    );
    draw_bar(
        out,
        Rect::new(core.x + 98.0, core.y + 8.0, (core.w - 108.0).max(12.0), 8.0),
        model.speed / 40.0,
        t.accent_primary.fg,
        None,
    );
    if let Some(pct) = model.power_pct {
        let fg = if pct < 100 {
            t.func_power.fg.with_alpha(pulse_alpha(model, 255, 130))
        } else {
            t.func_power.fg
        };
        out.styled_text(
            core.x + 10.0,
            core.y + 23.0,
            format!("{} {pct}%", model.labels.power_label),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(82.0),
            fg,
            Align::Left,
        );
        draw_bar(
            out,
            Rect::new(
                core.x + 98.0,
                core.y + 26.0,
                (core.w - 108.0).max(12.0),
                7.0,
            ),
            f32::from(pct) / 100.0,
            fg,
            None,
        );
    }
    core
}
