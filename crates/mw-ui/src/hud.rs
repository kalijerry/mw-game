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

mod held_fade;
pub use held_fade::{HeldFade, HELD_FADE_SECS, HELD_HOLD_SECS};

pub use crate::pixel::ART;
/// 快捷栏格子边长，格子之间没有缝。
pub const HOTBAR_SLOT: f32 = 20.0 * ART;
/// 历练条顶端到快捷栏格子顶端的距离（仅在有历练进度时占用）。
pub const XP_LIFT: f32 = 8.0 * ART;
/// 历练条高度。
pub const XP_HEIGHT: f32 = 5.0 * ART;

const XP_SEGMENTS: usize = 18;
const TEXT_SIZE: f32 = 12.0;

pub fn hotbar_rects(size: (f32, f32)) -> Vec<Rect> {
    let x = ((size.0 - HOTBAR_SLOT * HOTBAR as f32) / 2.0).floor();
    let y = size.1 - HOTBAR_SLOT - 4.0 * ART;
    (0..HOTBAR)
        .map(|i| Rect::new(x + i as f32 * HOTBAR_SLOT, y, HOTBAR_SLOT, HOTBAR_SLOT))
        .collect()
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
            // 无历练条时收回 XP_LIFT 垂直空间。
            let lift = match (survival, show_xp) {
                (true, true) => 39.0 * ART,
                (true, false) => 31.0 * ART,
                (false, _) => 12.0 * ART,
            };
            shadowed(
                out,
                tokens,
                (size.0 / 2.0, row.y - lift),
                &crate::i18n::item_def_name(data.items.get(s.item)),
                TEXT_SIZE + 2.0,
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
    let inner = r.inset(1.0);
    out.skin("slot", r, |out| {
        out.fill_rounded(inner, slot_r, tokens.surface_recessed.with_alpha(210));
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

fn stack(out: &mut DrawList, tokens: &ThemeTokens, reg: &ItemRegistry, r: Rect, s: ItemStack) {
    out.item(
        r.inset(2.0 * ART),
        s.item,
        Color::rgb(reg.get(s.item).color),
    );
    durability_bar(out, reg, r.inset(ART), s);
    if s.count > 1 {
        shadowed(
            out,
            tokens,
            (r.right() - 1.5 * ART, r.bottom() - 15.0),
            &s.count.to_string(),
            FONT_CAPTION + 1.0,
            FontStyle::MonoNumeric,
            Align::Right,
            1.0,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn shadowed(
    out: &mut DrawList,
    tokens: &ThemeTokens,
    at: (f32, f32),
    text: &str,
    size: f32,
    style: FontStyle,
    align: Align,
    alpha: f32,
) {
    let a = (alpha * 255.0).round() as u8;
    let shadow_c = tokens
        .border_default
        .with_alpha((alpha * 210.0).round() as u8);
    out.styled_text(
        at.0 + 1.0,
        at.1 + 1.0,
        text,
        size,
        style,
        None,
        shadow_c,
        align,
    );
    out.styled_text(
        at.0,
        at.1,
        text,
        size,
        style,
        None,
        tokens.text_primary.with_alpha(a),
        align,
    );
}

fn xp_groove(out: &mut DrawList, tokens: &ThemeTokens, classic: bool, r: Rect, ratio: f32) {
    let radius = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    out.skin("bar_xp_bg", r, |out| {
        out.fill_rounded(r, radius, tokens.surface_recessed);
        out.frame_rounded(r, radius, tokens.border_default, 1.0);
    });
    let inner = r.inset(1.5);
    let filled_w = (inner.w * ratio.clamp(0.0, 1.0)).floor();
    if filled_w > 0.0 {
        let fill_r = Rect::new(inner.x, inner.y, filled_w, inner.h);
        out.skin("bar_xp_fill", fill_r, |out| {
            out.fill_rounded(fill_r, radius, tokens.func_logistics.fg);
        });
    }
    for i in 1..XP_SEGMENTS {
        let x = (inner.w * i as f32 / XP_SEGMENTS as f32).round();
        out.fill(
            Rect::new(inner.x + x, inner.y, 1.0, inner.h),
            tokens.border_default.with_alpha(150),
        );
    }
}

#[cfg(test)]
mod tests;
