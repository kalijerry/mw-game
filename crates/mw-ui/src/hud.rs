//! 游戏中的常驻界面：快捷栏、按需历练条、准星、自动淡出的手持物品名。
//!
//! 尺寸按“美术像素”排：一个美术像素是 [`ART`] 个界面单位，界面缩放取整数时
//! 边框和刻度都落在整像素上。视觉表面统一跟随「暮锻曜仪」[`crate::tokens::ThemeTokens`]，
//! 并保留 `GuiSkin` 贴图槽位覆盖兼容性。

use mw_items::player::HOTBAR;
use mw_items::{BookmarkStore, ItemRegistry, ItemStack, PlayerInv};

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::hud_tracker::HudTrackerConfig;
use crate::skin::Look;
use crate::tokens::{Radius, ThemeTokens, FONT_CAPTION, FONT_MICRO};
use crate::widgets::durability_bar;
use crate::Data;

mod attack_bar;
mod held_fade;
pub use attack_bar::{draw_attack_cooldown, ATTACK_BAR_H, ATTACK_BAR_OFFSET_Y, ATTACK_BAR_W};
pub use held_fade::{HeldFade, HELD_FADE_SECS, HELD_HOLD_SECS};

pub use crate::pixel::ART;
mod stack_ops;
use stack_ops::shadowed;
use stack_ops::stack;
use stack_ops::xp_groove;

/// 快捷栏格子边长，格子之间没有缝。
pub const HOTBAR_SLOT: f32 = 20.0 * ART;
/// 历练条顶端到快捷栏格子顶端的距离（仅在有历练进度时占用）。
pub const XP_LIFT: f32 = 8.0 * ART;
/// 历练条高度。
pub const XP_HEIGHT: f32 = 5.0 * ART;

const XP_SEGMENTS: usize = 18;

/// 手持物品名的逻辑字号，供桌面 HUD 计算提示条与文字的间距。
pub const HELD_NAME_SIZE: f32 = 14.0;

pub fn hotbar_rects(size: (f32, f32)) -> Vec<Rect> {
    let x = ((size.0 - HOTBAR_SLOT * HOTBAR as f32) / 2.0).floor();
    let y = hotbar_top(size.1);
    (0..HOTBAR)
        .map(|i| Rect::new(x + i as f32 * HOTBAR_SLOT, y, HOTBAR_SLOT, HOTBAR_SLOT))
        .collect()
}

fn hotbar_top(height: f32) -> f32 {
    height - HOTBAR_SLOT - 4.0 * ART
}

/// 手持物品名的文字锚点纵坐标，单位与快捷栏相同。
pub fn held_name_y(height: f32, survival: bool, show_xp: bool) -> f32 {
    // 无历练条时收回 XP_LIFT 垂直空间。
    let lift = match (survival, show_xp) {
        (true, true) => 39.0 * ART,
        (true, false) => 31.0 * ART,
        (false, _) => 12.0 * ART,
    };
    hotbar_top(height) - lift
}

/// 快捷栏外框矩形（用于 `Stage` 占位与生存体征锚定）。
pub fn hotbar_bounds(size: (f32, f32)) -> Rect {
    let rects = hotbar_rects(size);
    let (first, last) = (rects[0], rects[rects.len() - 1]);
    Rect::new(first.x, first.y, last.right() - first.x, first.h)
}

/// 快捷栏连同外框与生存状态槽的避让边界，供 HUD 追踪清单与浮层避开。
pub fn hotbar_bounds_rect(size: (f32, f32), survival: bool) -> Rect {
    let rects = hotbar_rects(size);
    let (first, last) = (rects[0], rects[rects.len() - 1]);
    let extra_top = if survival { 44.0 * ART } else { 16.0 * ART };
    Rect::new(
        first.x - 4.0 * ART,
        first.y - extra_top,
        last.right() - first.x + 8.0 * ART,
        first.h + extra_top + 4.0 * ART,
    )
}

/// 画常驻 HUD 并叠加已钉选的屏角备料追踪清单，返回追踪清单外框。
#[allow(clippy::too_many_arguments)]
pub fn draw_with_tracker(
    data: &Data,
    player: &PlayerInv,
    bookmarks: &BookmarkStore,
    tracker: &HudTrackerConfig,
    size: (f32, f32),
    survival: bool,
    avoid: &[Rect],
    out: &mut DrawList,
) -> Option<Rect> {
    draw(data, player, size, survival, out);
    crate::hud_tracker::draw(data, player, bookmarks, tracker, size, survival, avoid, out)
}

/// 兼容入口：默认无历练进度（隐藏空经验槽）、手持物品名完全可见。
pub fn draw(data: &Data, player: &PlayerInv, size: (f32, f32), survival: bool, out: &mut DrawList) {
    draw_with_state(data, player, size, survival, None, 1.0, false, out);
}

/// 绘制常驻 HUD。
///
/// - `xp_ratio`: `Some(0.0..=1.0)` 时渲染精工历练条；`None` 时隐藏空槽以回收垂直空间。
/// - `held_alpha`: 手持物品名不透明度（`0.0..=1.0`），由 [`HeldFade`] 驱动。
/// - `dead`: 玩家已死亡时不画准星（死亡界面盖在上面）。
#[allow(clippy::too_many_arguments)]
pub fn draw_with_state(
    data: &Data,
    player: &PlayerInv,
    size: (f32, f32),
    survival: bool,
    xp_ratio: Option<f32>,
    held_alpha: f32,
    dead: bool,
    out: &mut DrawList,
) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let bar_r = if classic {
        Radius::R0.corners()
    } else if out.look == Look::Glass {
        Radius::R2.corners()
    } else {
        Radius::R1.corners()
    };
    if !dead {
        crosshair(size, tokens, out);
    }
    let rects = hotbar_rects(size);
    let (first, last) = (rects[0], rects[rects.len() - 1]);
    let row = Rect::new(first.x, first.y, last.right() - first.x, first.h);
    let frame = row.inset(-ART);
    out.skin("hotbar_tray", frame, |out| {
        out.fill_rounded(frame, bar_r, tokens.surface_hud);
        if !classic {
            out.highlight_edge(frame, bar_r, tokens.border_highlight);
        }
        out.frame_rounded(frame, bar_r, tokens.border_default, 1.0);
    });
    for (i, r) in rects.iter().enumerate() {
        well(out, tokens, classic, *r, i);
    }
    // 选中框要先于图标画：材质包的框中心可以不透明。
    if let Some(r) = rects.get(player.selected) {
        selection(out, tokens, classic, *r);
    }
    for (i, r) in rects.iter().enumerate() {
        if let Some(s) = player.inv.get(i) {
            stack(out, tokens, data.items, *r, s);
        }
    }
    let show_xp = survival && xp_ratio.is_some();
    if let Some(ratio) = xp_ratio.filter(|_| survival) {
        xp_groove(
            out,
            tokens,
            classic,
            Rect::new(row.x, row.y - XP_LIFT, row.w, XP_HEIGHT),
            ratio,
        );
    }
    let alpha = held_alpha.clamp(0.0, 1.0);
    if alpha > 0.01 {
        if let Some(s) = player.held() {
            shadowed(
                out,
                tokens,
                (size.0 / 2.0, held_name_y(size.1, survival, show_xp)),
                &crate::i18n::item_def_name(data.items.get(s.item)),
                HELD_NAME_SIZE,
                FontStyle::Semibold,
                Align::Center,
                alpha,
            );
        }
    }
}

fn crosshair(size: (f32, f32), tokens: &ThemeTokens, out: &mut DrawList) {
    let (cx, cy) = (size.0 / 2.0, size.1 / 2.0);
    let r = Rect::new(cx - 8.0, cy - 8.0, 16.0, 16.0);
    let color = tokens.text_primary.with_alpha(205);
    out.skin("crosshair", r, |out| {
        out.fill(Rect::new(cx - 1.0, cy - 8.0, 2.0, 16.0), color);
        out.fill(Rect::new(cx - 8.0, cy - 1.0, 16.0, 2.0), color);
    });
}

fn well(out: &mut DrawList, tokens: &ThemeTokens, classic: bool, r: Rect, index: usize) {
    let slot_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let glass = out.look == Look::Glass;
    let inner = r.inset(if glass { 2.0 } else { 1.0 });
    out.skin("slot", r, |out| {
        out.fill_rounded(
            inner,
            slot_r,
            tokens
                .surface_recessed
                .with_alpha(if glass { 150 } else { 210 }),
        );
        out.frame_rounded(inner, slot_r, tokens.border_subtle, 1.0);
    });
    out.styled_text(
        inner.x + 2.5,
        inner.y + 1.5,
        (index + 1).to_string(),
        FONT_MICRO.min(9.0),
        FontStyle::MonoNumeric,
        None,
        tokens.text_disabled,
        Align::Left,
    );
}

fn selection(out: &mut DrawList, tokens: &ThemeTokens, classic: bool, r: Rect) {
    if out.look == Look::Glass {
        let inner = r.inset(1.0);
        let radius = Radius::R1.corners();
        out.skin("hotbar_selected", inner, |out| {
            out.fill_rounded(inner, radius, tokens.accent_primary.bg);
            out.frame_rounded(inner, radius, tokens.border_focus, 2.0);
        });
        return;
    }
    let outer = r.inset(-ART);
    let radius = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    out.skin("hotbar_selected", outer, |out| {
        out.frame_rounded(outer, radius, tokens.border_default, 1.0);
        out.frame_rounded(outer.inset(1.0), radius, tokens.border_focus, 2.0);
    });
}

#[cfg(test)]
mod tests;
