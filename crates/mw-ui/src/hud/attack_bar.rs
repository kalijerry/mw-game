//! 准星下方的近战攻速冷却细条：蓄力期间显示填充进度，满蓄力可短暂闪示就绪指示。

use crate::draw::{Color, DrawList, Rect};
use crate::tokens::Radius;

/// 冷却条逻辑宽度（像素）。
pub const ATTACK_BAR_W: f32 = 24.0;
/// 冷却条逻辑高度（像素）。
pub const ATTACK_BAR_H: f32 = 2.0;
/// 冷却条中心相对准星中心的垂直偏移（像素）。
pub const ATTACK_BAR_OFFSET_Y: f32 = 12.0;

/// 在准星正下方绘制近战攻速冷却细条。
///
/// - `charge_ratio`: `None` 时隐藏；`Some(0.0..1.0)` 时绘制背景槽与进度条。
/// - `Some(1.0)` 且 `full_flash == false` 时自动隐藏，保持准星清爽。
pub fn draw_attack_cooldown(
    out: &mut DrawList,
    size: (f32, f32),
    charge_ratio: Option<f32>,
    full_flash: bool,
) -> Option<Rect> {
    let ratio = charge_ratio?.clamp(0.0, 1.0);
    if ratio >= 1.0 && !full_flash {
        return None;
    }
    let tokens = out.look.tokens();
    let cx = size.0 * 0.5;
    let cy = size.1 * 0.5 + ATTACK_BAR_OFFSET_Y;
    let bar = Rect::new(
        (cx - ATTACK_BAR_W * 0.5).floor(),
        cy.floor(),
        ATTACK_BAR_W,
        ATTACK_BAR_H,
    );
    let r = Radius::R0.corners();
    out.skin("bar_attack_bg", bar, |out| {
        out.fill_rounded(bar, r, tokens.surface_recessed.with_alpha(200));
    });
    let fill_color: Color = if ratio >= 1.0 {
        tokens.accent_primary.fg
    } else {
        tokens.text_primary.with_alpha(220)
    };
    let fill_w = (bar.w * ratio).round().clamp(1.0, bar.w);
    let fill = Rect::new(bar.x, bar.y, fill_w, bar.h);
    out.skin("bar_attack_fill", fill, |out| {
        out.fill_rounded(fill, r, fill_color);
    });
    Some(bar)
}
