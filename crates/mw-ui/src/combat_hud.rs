//! 战斗玩法包波次/首领/护盾 HUD 只读组件与通关结算摘要构建器。
//!
//! 本模块不依赖 `mw-combat` 或任何运行框架，只消费纯展示数据并输出 [`DrawList`]，
//! 结算面板复用 [`crate::VictoryOverlay`]（`VictoryTrack::Pack("combat")`）。

mod summary;
#[cfg(test)]
mod tests;

pub use summary::{build_combat_victory_summary, draw_shield_chip};

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};

/// 战斗试炼首领血条与阶段只读展示数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CombatBossView {
    /// 首领当前阶段（从 `1` 起算）。
    pub phase: u8,
    /// 首领当前生命值。
    pub hp: u32,
    /// 首领最大生命值。
    pub max_hp: u32,
    /// 词缀短标识列表（供文字无障碍展示）。
    pub affixes: Vec<String>,
    /// 距离狂暴的剩余游戏毫秒。
    pub enrage_remaining_ms: u64,
}

/// 战斗波次/首领/护盾提示 HUD 的只读展示模型。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CombatBannerView {
    /// 准备阶段倒计时（毫秒）；非准备阶段为 `None`。
    pub prep_remaining_ms: Option<u64>,
    /// 当前活跃波次 `(当前波序号, 总波数, 剩余毫秒)`。
    pub wave: Option<(u32, u32, u64)>,
    /// 当前活跃的首领战状态。
    pub boss: Option<CombatBossView>,
    /// 护盾提示 `(当前能量, 最大能量, 是否举盾中, 是否需松开再举)`。
    pub shield: Option<(u32, u32, bool, bool)>,
}

/// 以整数毫秒确定性地向上取整为秒数文本。
pub fn format_countdown_secs(remaining_ms: u64) -> String {
    remaining_ms.div_ceil(1000).to_string()
}

/// 绘制顶部居中的试炼准备/波次倒计时横幅，返回实际占用的逻辑矩形。
pub fn draw_wave_banner(
    out: &mut DrawList,
    center_x: f32,
    top_y: f32,
    max_w: f32,
    view: &CombatBannerView,
) -> Option<Rect> {
    let (title, sub) = if let Some(ms) = view.prep_remaining_ms {
        (
            crate::i18n::tr("ui.combat.prep_title"),
            crate::i18n::tr_args(
                "ui.combat.prep_countdown",
                &[("sec", &format_countdown_secs(ms))],
            ),
        )
    } else if let Some((wave, total, ms)) = view.wave {
        (
            crate::i18n::tr_args(
                "ui.combat.wave_title",
                &[("wave", &wave.to_string()), ("total", &total.to_string())],
            ),
            crate::i18n::tr_args(
                "ui.combat.wave_countdown",
                &[("sec", &format_countdown_secs(ms))],
            ),
        )
    } else {
        return None;
    };

    let tokens = out.look.tokens();
    let r = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let w = max_w.clamp(160.0, 320.0);
    let rect = Rect::new((center_x - w * 0.5).floor(), top_y, w, 34.0);

    crate::draw::hint_label(out, rect, &format!("{title} · {sub}"));
    crate::draw::set_last_hint_id(out, crate::draw::UiRole::Label, "combat_wave_banner");
    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_base);
        out.frame_rounded(rect, r, tokens.func_power.fg, 1.0);
    });
    out.styled_text(
        rect.x + 10.0,
        rect.y + 8.0,
        title,
        FONT_BODY,
        FontStyle::Semibold,
        Some((rect.w * 0.65).max(60.0)),
        tokens.text_primary,
        Align::Left,
    );
    out.styled_text(
        rect.right() - 10.0,
        rect.y + 9.0,
        sub,
        FONT_CAPTION,
        FontStyle::Regular,
        Some((rect.w * 0.35).max(40.0)),
        tokens.func_power.fg,
        Align::Right,
    );
    Some(rect)
}

/// 绘制顶部居中的试炼首领血条与阶段标识，返回实际占用的逻辑矩形。
pub fn draw_boss_banner(
    out: &mut DrawList,
    center_x: f32,
    top_y: f32,
    max_w: f32,
    boss: &CombatBossView,
) -> Option<Rect> {
    if boss.max_hp == 0 {
        return None;
    }
    let tokens = out.look.tokens();
    let r = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let w = max_w.clamp(180.0, 340.0);
    let rect = Rect::new((center_x - w * 0.5).floor(), top_y, w, 48.0);
    let phase_text = crate::i18n::tr_args(
        "ui.combat.boss_phase",
        &[("phase", &boss.phase.max(1).to_string())],
    );
    let hp_text = crate::i18n::tr_args(
        "ui.combat.boss_hp",
        &[
            ("hp", &boss.hp.to_string()),
            ("max", &boss.max_hp.to_string()),
        ],
    );
    let enrage_text = crate::i18n::tr_args(
        "ui.combat.boss_enrage",
        &[("sec", &format_countdown_secs(boss.enrage_remaining_ms))],
    );
    let title = format!("{} · {phase_text}", crate::i18n::tr("ui.combat.boss_title"));

    crate::draw::hint_label(out, rect, &format!("{title} {hp_text} {enrage_text}"));
    crate::draw::set_last_hint_id(out, crate::draw::UiRole::Label, "combat_boss_bar");
    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_base);
        out.frame_rounded(rect, r, tokens.func_danger.fg, 1.25);
    });
    out.styled_text(
        rect.x + 10.0,
        rect.y + 6.0,
        title,
        FONT_BODY,
        FontStyle::Semibold,
        Some((rect.w * 0.62).max(60.0)),
        tokens.text_primary,
        Align::Left,
    );
    out.styled_text(
        rect.right() - 10.0,
        rect.y + 7.0,
        format!("{hp_text} · {enrage_text}"),
        FONT_CAPTION,
        FontStyle::Regular,
        Some((rect.w * 0.42).max(40.0)),
        tokens.text_secondary,
        Align::Right,
    );

    let bar = Rect::new(rect.x + 10.0, rect.bottom() - 12.0, rect.w - 20.0, 6.0);
    out.fill_rounded(bar, Radius::R0.corners(), tokens.surface_recessed);
    let ratio = (boss.hp as f32 / boss.max_hp as f32).clamp(0.0, 1.0);
    if ratio > 0.0 {
        let fill = Rect::new(bar.x, bar.y, (bar.w * ratio).max(2.0), bar.h);
        out.fill_rounded(fill, Radius::R0.corners(), tokens.func_danger.fg);
    }
    for frac in [0.25_f32, 0.5_f32] {
        let sx = (bar.x + bar.w * frac).floor();
        out.fill(Rect::new(sx, bar.y, 1.0, bar.h), tokens.surface_base);
    }
    Some(rect)
}
