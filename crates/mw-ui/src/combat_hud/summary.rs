//! 战斗护盾状态条与 `VictoryTrack::Pack("combat")` 通关结算摘要构建器。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::mainline::format_clear_time;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION};
use crate::victory_overlay::{VictoryStat, VictorySummary, VictoryTrack};

/// 绘制带文字状态的紧凑护盾状态条（静音/灰度下仍可区分举盾、需松开与充能中）。
pub fn draw_shield_chip(
    out: &mut DrawList,
    center_x: f32,
    top_y: f32,
    cur: u32,
    max: u32,
    raised: bool,
    needs_release: bool,
) -> Option<Rect> {
    if max == 0 || (!raised && !needs_release && cur >= max) {
        return None;
    }
    let key = if needs_release {
        "ui.combat.shield_release"
    } else if raised {
        "ui.combat.shield_raised"
    } else {
        "ui.combat.shield_recharge"
    };
    let label = crate::i18n::tr_args(key, &[("cur", &cur.to_string()), ("max", &max.to_string())]);
    let tokens = out.look.tokens();
    let r = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let w = 132.0;
    let h = 24.0;
    let rect = Rect::new((center_x - w * 0.5).floor(), top_y, w, h);
    let border = if needs_release {
        tokens.func_danger.fg
    } else if raised {
        tokens.func_fluid.fg
    } else {
        tokens.border_default
    };
    crate::draw::hint_label(out, rect, &label);
    crate::draw::set_last_hint_id(out, crate::draw::UiRole::Label, "combat_shield_status");
    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_base);
        out.frame_rounded(rect, r, border, 1.0);
    });
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + 4.0,
        label,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some(rect.w - 8.0),
        tokens.text_primary,
        Align::Center,
    );
    Some(rect)
}

/// 构建供 [`crate::VictoryOverlay`] 使用的战斗试炼通关结算摘要（`VictoryTrack::Pack("combat")`）。
pub fn build_combat_victory_summary(
    run_id: u64,
    first_clear: bool,
    cleared_at_ms: u64,
    kills: u64,
    reward_items: u32,
) -> VictorySummary {
    let summary_key = if first_clear {
        "ui.combat.victory_summary_first"
    } else {
        "ui.combat.victory_summary"
    };
    let first_value = if first_clear {
        crate::i18n::tr("ui.combat.first_clear_yes")
    } else {
        crate::i18n::tr("ui.combat.first_clear_no")
    };
    VictorySummary {
        track: VictoryTrack::Pack("combat"),
        title: crate::i18n::tr("ui.combat.victory_title"),
        summary: crate::i18n::tr(summary_key),
        stats: vec![
            VictoryStat {
                label: crate::i18n::tr("ui.combat.stat_run"),
                value: format!("#{run_id}"),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.combat.stat_clear_time"),
                value: format_clear_time(cleared_at_ms),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.combat.stat_kills"),
                value: kills.to_string(),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.combat.stat_rewards"),
                value: reward_items.to_string(),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.combat.stat_first_clear"),
                value: first_value,
            },
        ],
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}
