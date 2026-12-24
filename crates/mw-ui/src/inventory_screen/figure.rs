//! 背包窗口里的动态装备人物框与 1.5px 线性语义装备槽图标。
//!
//! 人物框随已穿戴护甲（头盔/胸甲/护腿/靴子）、主副手物品与收纳包实时更新轮廓和材质色，
//! 底部附等宽护甲/韧性摘要条；所有颜色避开纯黑 `#000000`。

use mw_items::expand::STRAP_SLOTS;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::pixel::{sunken, SUNKEN};
use crate::skin::Look;
use crate::slots::{Region, SlotPanel, Target};
use crate::tokens::{Radius, FONT_MICRO};
use crate::widgets;

/// 浅灰/亮色槽位上使用深色半透明剪影。
const GHOST_LIGHT: Color = Color(0, 0, 0, 70);
/// 深色槽位（原生深青灰与现代暗）上使用浅色半透明剪影。
const GHOST_DARK: Color = Color(255, 255, 255, 64);

fn tint_color(c: Color, delta: i16) -> Color {
    let shift = |v: u8| (i16::from(v) + delta).clamp(16, 250) as u8;
    Color(shift(c.0), shift(c.1), shift(c.2), c.3)
}

fn slot_color(reg: &ItemRegistry, stack: Option<ItemStack>) -> Option<Color> {
    stack.map(|s| Color::rgb(reg.get(s.item).color))
}

/// 动态装备人物框：随穿戴护甲、主副手与收纳包实时反馈装备轮廓与色调，底部附护甲/韧性读数。
pub(super) fn draw(out: &mut DrawList, frame: Rect, reg: &ItemRegistry, player: &PlayerInv) {
    let tokens = out.look.tokens();
    out.skin("panel_inset", frame, |out| {
        if out.look == Look::Classic {
            sunken(out, frame, SUNKEN);
        } else {
            let rad = Radius::R2.corners();
            out.fill_rounded(frame, rad, tokens.surface_recessed);
            out.frame_rounded(frame, rad, tokens.border_default, 1.0);
        }
    });
    let head_c = slot_color(reg, player.armor.get(0));
    let chest_c = slot_color(reg, player.armor.get(1));
    let legs_c = slot_color(reg, player.armor.get(2));
    let boots_c = slot_color(reg, player.armor.get(3));
    let back_c = slot_color(reg, player.back.get(0));
    let main_c = slot_color(reg, player.held());
    let off_c = slot_color(reg, player.off.get(0));

    let (x, y) = (frame.x, frame.y);
    let mut part = |cx: f32, cy: f32, w: f32, h: f32, c: Color| {
        out.fill(Rect::new(x + cx * 2.0, y + cy * 2.0, w * 2.0, h * 2.0), c);
    };

    // 收纳包背影（穿戴收纳包时显示在肩后两侧）。
    if let Some(bc) = back_c {
        part(8.0, 22.0, 22.0, 18.0, tint_color(bc, -24));
        part(10.0, 20.0, 18.0, 3.0, tint_color(bc, 16));
    }

    // 头部基础轮廓 + 头盔覆层。
    part(13.0, 11.0, 12.0, 10.0, Color::rgb(0xc99a73));
    part(16.0, 14.0, 2.0, 2.0, Color::rgb(0x2a2e36));
    part(21.0, 14.0, 2.0, 2.0, Color::rgb(0x2a2e36));
    if let Some(hc) = head_c {
        part(11.0, 6.0, 16.0, 7.0, hc);
        part(10.0, 11.0, 18.0, 3.0, tint_color(hc, -20));
        part(11.0, 14.0, 3.0, 5.0, tint_color(hc, -12));
        part(24.0, 14.0, 3.0, 5.0, tint_color(hc, -12));
        part(13.0, 7.0, 10.0, 2.0, tint_color(hc, 26));
    } else {
        part(12.0, 7.0, 14.0, 5.0, Color::rgb(0x52463c));
    }

    // 躯干与手臂 + 胸甲覆层。
    let torso = chest_c.unwrap_or(Color::rgb(0x3f6f9f));
    let arm = chest_c
        .map(|c| tint_color(c, -16))
        .unwrap_or(Color::rgb(0x35608a));
    part(10.0, 22.0, 18.0, 18.0, torso);
    part(5.0, 23.0, 5.0, 14.0, arm);
    part(28.0, 23.0, 5.0, 14.0, arm);
    if let Some(cc) = chest_c {
        // 胸甲肩甲与胸前高光。
        part(4.0, 21.0, 7.0, 5.0, tint_color(cc, 22));
        part(27.0, 21.0, 7.0, 5.0, tint_color(cc, 22));
        part(14.0, 24.0, 10.0, 3.0, tint_color(cc, 28));
        part(10.0, 37.0, 18.0, 3.0, tint_color(cc, -28));
    } else {
        part(16.0, 22.0, 6.0, 7.0, Color::rgb(0x2f547a));
    }
    // 双手。
    part(5.0, 37.0, 5.0, 4.0, Color::rgb(0xc99a73));
    part(28.0, 37.0, 5.0, 4.0, Color::rgb(0xc99a73));

    // 腿部 + 护腿覆层。
    let leg = legs_c.unwrap_or(Color::rgb(0x39404d));
    part(10.0, 40.0, 18.0, 4.0, tint_color(leg, -10));
    part(10.0, 44.0, 8.0, 11.0, leg);
    part(20.0, 44.0, 8.0, 11.0, leg);
    if let Some(lc) = legs_c {
        let hi = tint_color(lc, 20);
        part(11.0, 46.0, 3.0, 7.0, hi);
        part(21.0, 46.0, 3.0, 7.0, hi);
    }
    // 靴子。
    let boot = boots_c.unwrap_or(Color::rgb(0x2a231e));
    part(9.0, 55.0, 9.0, 5.0, boot);
    part(20.0, 55.0, 9.0, 5.0, boot);
    if let Some(bc) = boots_c {
        let hi = tint_color(bc, 26);
        part(10.0, 55.0, 7.0, 2.0, hi);
        part(21.0, 55.0, 7.0, 2.0, hi);
    }
    // 主副手持物。
    if let Some(hand_c) = main_c {
        part(31.0, 28.0, 3.0, 12.0, tint_color(hand_c, -14));
        part(30.0, 25.0, 5.0, 5.0, tint_color(hand_c, 24));
    }
    if let Some(oc) = off_c {
        part(2.0, 31.0, 6.0, 11.0, oc);
        part(3.0, 32.0, 4.0, 3.0, tint_color(oc, 28));
    }
    // 底部护甲/韧性摘要条。
    let stats = player.armor_stats(reg);
    let bar = Rect::new(frame.x + 3.0, frame.bottom() - 16.0, frame.w - 6.0, 13.0);
    out.fill(bar, tokens.surface_base.with_alpha(210));
    let summary = if stats.toughness > 0 {
        format!("D{} T{}", stats.defense, stats.toughness)
    } else {
        format!("DEF {}", stats.defense)
    };
    let c = if stats.defense > 0 {
        tokens.accent_primary.fg
    } else {
        tokens.text_secondary
    };
    out.styled_text(
        bar.x + bar.w * 0.5,
        bar.y + 1.5,
        summary,
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some(bar.w - 4.0),
        c,
        Align::Center,
    );
}

/// 下标与 [`mw_items::player_trinkets::TRINKET_KINDS`] 一致。
const TRINKET_HINTS: [&str; 6] = [
    "ui.inv.trinket.head",
    "ui.inv.trinket.necklace",
    "ui.inv.trinket.ring",
    "ui.inv.trinket.ring",
    "ui.inv.trinket.belt",
    "ui.inv.trinket.charm",
];

/// 下标与 [`mw_items::armor::ARMOR_KINDS`] 一致。
const ARMOR_HINTS: [&str; 4] = [
    "ui.inv.armor.head",
    "ui.inv.armor.chest",
    "ui.inv.armor.legs",
    "ui.inv.armor.boots",
];

fn equipment(t: Target) -> Option<&'static str> {
    match t.region {
        Region::Upgrade if t.index < STRAP_SLOTS => Some("ui.inv.strap_slot"),
        Region::Upgrade => Some("ui.inv.core_slot"),
        Region::Back => Some("ui.inv.back"),
        Region::Off => Some("ui.inv.offhand"),
        Region::Trinket => TRINKET_HINTS.get(t.index).copied(),
        Region::Armor => ARMOR_HINTS.get(t.index).copied(),
        _ => None,
    }
}

fn stroke_box(out: &mut DrawList, r: Rect, ghost: Color, x: f32, y: f32, w: f32, h: f32) {
    out.frame(Rect::new(r.x + x, r.y + y, w, h), ghost, 1.5);
}

fn stroke_bar(out: &mut DrawList, r: Rect, ghost: Color, x: f32, y: f32, w: f32, h: f32) {
    out.fill(Rect::new(r.x + x, r.y + y, w, h), ghost);
}

/// 空装备槽里画 1.5px 线性语义图标轮廓，保持明暗槽对比清晰。
pub(super) fn draw_marks(
    out: &mut DrawList,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
) {
    let ghost = match out.look {
        Look::Raw | Look::Dark => GHOST_DARK,
        Look::Classic | Look::Light => GHOST_LIGHT,
    };
    for &(r, t) in &panel.slots {
        if equipment(t).is_none() || stack_at(t).is_some() {
            continue;
        }
        match t.region {
            // 背带：斜挎带与金属扣。
            Region::Upgrade if t.index < STRAP_SLOTS => {
                out.polyline(
                    vec![[r.x + 9.0, r.y + 27.0], [r.x + 27.0, r.y + 9.0]],
                    ghost,
                    1.5,
                    false,
                );
                stroke_box(out, r, ghost, 14.0, 14.0, 8.0, 8.0);
            }
            // 增容核：芯片外框与引脚。
            Region::Upgrade => {
                stroke_box(out, r, ghost, 12.0, 12.0, 12.0, 12.0);
                for at in [14.0, 20.0] {
                    stroke_bar(out, r, ghost, at, 8.5, 1.5, 3.5);
                    stroke_bar(out, r, ghost, at, 24.0, 1.5, 3.5);
                    stroke_bar(out, r, ghost, 8.5, at, 3.5, 1.5);
                    stroke_bar(out, r, ghost, 24.0, at, 3.5, 1.5);
                }
            }
            // 饰品：戒环与宝石。
            Region::Trinket => {
                out.arc(
                    [r.x + 18.0, r.y + 20.0],
                    7.0,
                    0.0,
                    std::f32::consts::TAU,
                    ghost,
                    1.5,
                );
                stroke_box(out, r, ghost, 14.5, 8.0, 7.0, 5.0);
            }
            // 护甲：头盔、胸甲、护腿、靴子线性剪影。
            Region::Armor => match t.index {
                0 => {
                    stroke_box(out, r, ghost, 9.0, 10.0, 18.0, 13.0);
                    stroke_bar(out, r, ghost, 9.0, 16.0, 18.0, 1.5);
                    stroke_bar(out, r, ghost, 9.0, 23.0, 5.0, 4.0);
                    stroke_bar(out, r, ghost, 22.0, 23.0, 5.0, 4.0);
                }
                1 => {
                    stroke_box(out, r, ghost, 11.0, 11.0, 14.0, 16.0);
                    stroke_box(out, r, ghost, 6.5, 9.0, 5.5, 7.0);
                    stroke_box(out, r, ghost, 24.0, 9.0, 5.5, 7.0);
                }
                2 => {
                    stroke_box(out, r, ghost, 10.0, 9.0, 16.0, 6.0);
                    stroke_box(out, r, ghost, 10.0, 15.0, 6.5, 12.0);
                    stroke_box(out, r, ghost, 19.5, 15.0, 6.5, 12.0);
                }
                _ => {
                    stroke_box(out, r, ghost, 9.0, 10.0, 6.0, 12.0);
                    stroke_box(out, r, ghost, 7.0, 21.0, 8.0, 6.0);
                    stroke_box(out, r, ghost, 21.0, 10.0, 6.0, 12.0);
                    stroke_box(out, r, ghost, 21.0, 21.0, 8.0, 6.0);
                }
            },
            // 收纳包：提手与包身。
            Region::Back => {
                stroke_box(out, r, ghost, 14.0, 8.0, 8.0, 4.0);
                stroke_box(out, r, ghost, 10.0, 12.0, 16.0, 16.0);
                stroke_bar(out, r, ghost, 10.0, 18.0, 16.0, 1.5);
            }
            // 副手：盾形。
            _ => {
                out.polyline(
                    vec![
                        [r.x + 10.0, r.y + 9.0],
                        [r.x + 26.0, r.y + 9.0],
                        [r.x + 26.0, r.y + 20.0],
                        [r.x + 18.0, r.y + 27.5],
                        [r.x + 10.0, r.y + 20.0],
                    ],
                    ghost,
                    1.5,
                    true,
                );
                stroke_bar(out, r, ghost, 17.25, 11.0, 1.5, 13.0);
            }
        }
    }
}

/// 指针停在空装备槽上时的说明。
pub(super) fn draw_hint(
    out: &mut DrawList,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    screen: (f32, f32),
) {
    let Some(t) = panel.hit().filter(|&t| stack_at(t).is_none()) else {
        return;
    };
    if let Some(key) = equipment(t) {
        let (x, y) = panel.pointer;
        widgets::tooltip(out, &crate::i18n::tr(key), x, y, screen);
    }
}
