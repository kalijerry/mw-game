//! 生存背包侧翼的饮食营养平衡面板（纯视图数据，零 `mw-diet` / `mw-play` 依赖）。
//!
//! 展示 4 项核心营养均衡条、近 12 餐食物多样性计数徽章与 5 项实时饮食增益读数；
//! 全部绘制函数严格零发声，自适应暗色「暮锻」、浅色「瓷昼」与经典外观。

use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::pixel::{raised, RAISED};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Elevation, Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_MICRO};

/// 低营养告警阈值（百分比 `< 25` 显示危险高亮）。
pub const LOW_NUTRIENT_THRESHOLD: u8 = 25;

/// 饮食系统提供的 5 项实时百分比增益读数（与 `/diet` 输出 100% 一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DietBuffsView {
    /// 移动速度增益（百分比，正值加速）。
    pub move_speed: i32,
    /// 自然生命回复增益（百分比，正值加快）。
    pub regen: i32,
    /// 近战伤害增益（百分比，正值加伤）。
    pub melee: i32,
    /// 摔落伤害调整（百分比，正值表示减伤或遵循服务端符号约定）。
    pub fall_damage: i32,
    /// 挖掘速度增益（百分比，正值加速）。
    pub mine: i32,
}

/// 饮食营养平衡面板的纯只读视图快照，由桌面端从 `game.nutrition()` 与 `game.hunger_view()` 组装。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DietView {
    /// 当前是否处于启用营养统计的生存局（创造模式不显示本面板）。
    pub enabled: bool,
    /// 当前饱食度格数。
    pub bar: u32,
    /// 饱食度上限。
    pub max: u32,
    /// 饱和度（千分单位，例如 `4500` 表示 `4.5`）。
    pub saturation_milli: u32,
    /// 四项核心营养百分比：`[谷物, 果蔬, 肉蛋与植物蛋白, 乳制品]`（`0..=100`）。
    pub nutrients: [u8; 4],
    /// 近 12 餐食物多样性计数。
    pub variety: u8,
    /// 五项实时饮食增益。
    pub buffs: DietBuffsView,
}

/// 四类营养条的配置：语言键与语义色。
const NUTRIENT_ROWS: [(&str, Color); 4] = [
    ("ui.diet.grain", Color::rgb(0xd4a44a)),
    ("ui.diet.produce", Color::rgb(0x4ea864)),
    ("ui.diet.meat_egg", Color::rgb(0xd46a52)),
    ("ui.diet.dairy", Color::rgb(0x69addb)),
];

/// 在 `rect` 内绘制饮食营养平衡面板（零发声）。
pub fn draw_diet_panel(out: &mut DrawList, rect: Rect, diet: &DietView) {
    if rect.w < 40.0 || rect.h < 60.0 {
        return;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let rad = if classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    if !classic {
        if let Some(sh) = Elevation::E2.shadow(rad) {
            out.shadow(rect, sh);
        }
    }
    out.skin("panel_workbench", rect, |out| {
        if classic {
            raised(out, rect, RAISED);
        } else {
            out.fill_rounded(rect, rad, tokens.surface_base);
            out.highlight_edge(rect, rad, tokens.border_highlight);
            out.frame_rounded(rect, rad, tokens.border_default, 1.0);
        }
    });

    let inner = rect.inset(PAD);
    if inner.w <= 0.0 || inner.h <= 0.0 {
        return;
    }
    out.with_clip(inner, |out| {
        let mut y = inner.y;
        // 标题行 + 饱食/饱和等宽读数。
        out.styled_text(
            inner.x,
            y,
            crate::i18n::tr("ui.diet.title"),
            FONT_H2 - 2.0,
            FontStyle::Semibold,
            Some((inner.w - 44.0).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        if diet.max > 0 {
            let sat = format!("{:.1}", diet.saturation_milli as f32 / 1000.0);
            let readout = format!("{}/{} · {sat}", diet.bar, diet.max);
            out.styled_text(
                inner.right(),
                y + 1.0,
                readout,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(inner.w * 0.55),
                tokens.text_secondary,
                Align::Right,
            );
        }
        y += 20.0;
        out.fill(Rect::new(inner.x, y, inner.w, 1.0), tokens.border_subtle);
        y += 6.0;

        // 4 项核心营养均衡条。
        let bar_h = 7.0;
        let row_step = 26.0;
        for (idx, (key, color)) in NUTRIENT_ROWS.iter().enumerate() {
            let pct = diet.nutrients[idx].min(100);
            let low = pct < LOW_NUTRIENT_THRESHOLD;
            let label = crate::i18n::tr(key);
            let label_c = if low {
                tokens.func_danger.fg
            } else {
                tokens.text_primary
            };
            if low {
                out.icon(
                    Rect::new(inner.x, y + 1.0, 10.0, 10.0),
                    IconKind::Warn,
                    tokens.func_danger.fg,
                );
            }
            let lx = if low { inner.x + 13.0 } else { inner.x };
            out.styled_text(
                lx,
                y,
                label,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((inner.w - 46.0).max(30.0)),
                label_c,
                Align::Left,
            );
            out.styled_text(
                inner.right(),
                y,
                format!("{pct}%"),
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(36.0),
                if low {
                    tokens.func_danger.fg
                } else {
                    tokens.text_secondary
                },
                Align::Right,
            );
            let track = Rect::new(inner.x, y + 14.0, inner.w, bar_h);
            let bar_rad = if classic {
                Radius::R0.corners()
            } else {
                Radius::R1.corners()
            };
            out.fill_rounded(track, bar_rad, tokens.surface_recessed);
            let fill_w = (track.w * (f32::from(pct) / 100.0)).clamp(0.0, track.w);
            if fill_w > 0.5 {
                let fill_c = if low { tokens.func_danger.fg } else { *color };
                out.fill_rounded(
                    Rect::new(track.x, track.y, fill_w, track.h),
                    bar_rad,
                    fill_c,
                );
            }
            out.frame_rounded(
                track,
                bar_rad,
                if low {
                    tokens.func_danger.fg.with_alpha(180)
                } else {
                    tokens.border_subtle
                },
                1.0,
            );
            y += row_step;
        }

        y += 2.0;
        out.fill(Rect::new(inner.x, y, inner.w, 1.0), tokens.border_subtle);
        y += 6.0;

        // 多样性计数徽章。
        let pill_r = Rect::new(inner.x, y, inner.w, 20.0);
        let pill_rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let high_var = diet.variety >= 6;
        let pill_bg = if high_var {
            tokens.func_logistics.bg
        } else {
            tokens.surface_recessed
        };
        let pill_fg = if high_var {
            tokens.func_logistics.fg
        } else {
            tokens.text_primary
        };
        out.fill_rounded(pill_r, pill_rad, pill_bg);
        out.frame_rounded(pill_r, pill_rad, tokens.border_subtle, 1.0);
        out.styled_text(
            pill_r.x + 6.0,
            pill_r.y + 4.0,
            crate::i18n::tr("ui.diet.variety"),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some((pill_r.w - 38.0).max(30.0)),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            pill_r.right() - 6.0,
            pill_r.y + 4.0,
            format!("{}/12", diet.variety),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(36.0),
            pill_fg,
            Align::Right,
        );
        y += 26.0;

        // 5 项实时增益读数。
        out.styled_text(
            inner.x,
            y,
            crate::i18n::tr("ui.diet.buffs_title"),
            FONT_MICRO,
            FontStyle::Semibold,
            Some(inner.w),
            tokens.text_secondary,
            Align::Left,
        );
        y += 14.0;
        let b = diet.buffs;
        let buffs = [
            ("ui.diet.buff.move", b.move_speed, true),
            ("ui.diet.buff.regen", b.regen, true),
            ("ui.diet.buff.melee", b.melee, true),
            ("ui.diet.buff.fall", b.fall_damage, false),
            ("ui.diet.buff.mine", b.mine, true),
        ];
        let line_h = ((inner.bottom() - y) / 5.0).clamp(15.0, 20.0);
        for (key, val, positive_is_good) in buffs {
            if y + 12.0 > inner.bottom() + 1.0 {
                break;
            }
            let is_good = if positive_is_good { val > 0 } else { val < 0 };
            let is_bad = if positive_is_good { val < 0 } else { val > 0 };
            let val_color = if is_good {
                tokens.func_logistics.fg
            } else if is_bad {
                tokens.func_danger.fg
            } else {
                tokens.text_secondary
            };
            let formatted = if val > 0 {
                format!("+{val}%")
            } else {
                format!("{val}%")
            };
            out.styled_text(
                inner.x,
                y,
                crate::i18n::tr(key),
                FONT_BODY - 1.0,
                FontStyle::Regular,
                Some((inner.w - 44.0).max(30.0)),
                tokens.text_primary,
                Align::Left,
            );
            out.styled_text(
                inner.right(),
                y,
                formatted,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(42.0),
                val_color,
                Align::Right,
            );
            y += line_h;
        }
    });
}
