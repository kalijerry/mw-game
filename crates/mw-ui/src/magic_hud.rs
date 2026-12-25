//! 魔法玩法包主线 HUD 只读展示模型、失稳预警文案辅助与通关结算摘要构建。
//!
//! 本模块不依赖任何玩法规则包（如 `mw-mod-magic`），只消费宿主传入的只读数值与布尔标志，
//! 输出纯 `DrawList` 并复用 [`crate::VictoryOverlay`]（`VictoryTrack::Pack("magic")`）。

mod draw;
#[cfg(test)]
mod tests;

pub use draw::{draw_magic_hud_card, draw_magic_warp_banner};

use crate::mainline::format_clear_time;
use crate::victory_overlay::{VictoryStat, VictorySummary, VictoryTrack};

/// 魔法失稳告警等级（与 `mw-mod-magic` 的 `WarpView` 对齐，不直接依赖规则包）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MagicWarpAlert {
    /// 正常范围内。
    #[default]
    Normal,
    /// 已达预警阈值，建议投入稳谐砖。
    Warn,
    /// 已达停机阈值，新批次已阻断。
    Stop,
}

/// 魔法玩法包主线进度、谐场状态与失稳预警的纯展示快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MagicHudView {
    /// 卡片是否处于收起紧凑态。
    pub collapsed: bool,
    /// 当前区域谐场占比（`0..=100`）。
    pub field_pct: u8,
    /// 谐场过低警告阈值（默认 `25`）。
    pub field_low_threshold: u8,
    /// 已完成的核心研究节点数。
    pub research_done: usize,
    /// 核心研究节点总数。
    pub research_total: usize,
    /// 已完成有效读数的谐场区数。
    pub surveyed_zones: usize,
    /// 谐场勘测目标区数。
    pub surveyed_total: usize,
    /// 是否已完成共振晶注谐。
    pub crystal_infused: bool,
    /// 生质核心当前最高档位。
    pub life_core_tier: u8,
    /// 生质核心目标档位。
    pub life_core_tier_target: u8,
    /// 已完成的高阶仪式次数。
    pub high_rituals_done: u32,
    /// 高阶仪式目标次数。
    pub high_rituals_target: u32,
    /// 已达成的主线里程碑数量。
    pub milestones_done: usize,
    /// 主线里程碑目标数量。
    pub milestones_total: usize,
    /// 是否已达成稳态运转里程碑。
    pub stable_run_done: bool,
    /// 当前累计失稳计数。
    pub warp_counter: u32,
    /// 失稳预警阈值。
    pub warp_warn_at: u32,
    /// 失稳停机阈值。
    pub warp_stop_at: u32,
    /// 当前失稳告警等级。
    pub warp_alert: MagicWarpAlert,
    /// 五项通关条件中已锁存的数量。
    pub victory_completed: u8,
    /// 通关条件总数。
    pub victory_total: u8,
    /// 是否已完成一次通关结算登记。
    pub victory_settled: bool,
}

impl Default for MagicHudView {
    fn default() -> Self {
        Self {
            collapsed: false,
            field_pct: 100,
            field_low_threshold: 25,
            research_done: 0,
            research_total: 0,
            surveyed_zones: 0,
            surveyed_total: 9,
            crystal_infused: false,
            life_core_tier: 0,
            life_core_tier_target: 3,
            high_rituals_done: 0,
            high_rituals_target: 1,
            milestones_done: 0,
            milestones_total: 7,
            stable_run_done: false,
            warp_counter: 0,
            warp_warn_at: 20,
            warp_stop_at: 40,
            warp_alert: MagicWarpAlert::Normal,
            victory_completed: 0,
            victory_total: 5,
            victory_settled: false,
        }
    }
}

impl MagicHudView {
    /// 当前区域谐场占比是否低于生长阈值。
    pub fn field_low(&self) -> bool {
        self.field_pct < self.field_low_threshold
    }

    /// 返回当前最靠前未完成阶段对应的本地化标题键。
    pub fn stage_key(&self) -> &'static str {
        if self.victory_settled
            || (self.victory_total > 0 && self.victory_completed >= self.victory_total)
        {
            return "ui.magic.hud.stage.done";
        }
        if self.research_total == 0 || self.research_done < self.research_total {
            return "ui.magic.hud.stage.research";
        }
        if self.surveyed_zones < self.surveyed_total {
            return "ui.magic.hud.stage.survey";
        }
        if !self.crystal_infused {
            return "ui.magic.hud.stage.crystal";
        }
        if self.life_core_tier < self.life_core_tier_target
            || self.high_rituals_done < self.high_rituals_target
        {
            return "ui.magic.hud.stage.altar";
        }
        if !self.stable_run_done || self.milestones_done < self.milestones_total {
            return "ui.magic.hud.stage.stable";
        }
        "ui.magic.hud.stage.done"
    }

    /// 生成当前阶段缺口的本地化描述行。
    pub fn gap_line(&self) -> String {
        match self.stage_key() {
            "ui.magic.hud.stage.research" => crate::i18n::tr_args(
                "ui.magic.hud.gap.research",
                &[
                    ("done", &self.research_done.to_string()),
                    ("total", &self.research_total.to_string()),
                ],
            ),
            "ui.magic.hud.stage.survey" => crate::i18n::tr_args(
                "ui.magic.hud.gap.survey",
                &[
                    ("done", &self.surveyed_zones.to_string()),
                    ("total", &self.surveyed_total.to_string()),
                ],
            ),
            "ui.magic.hud.stage.crystal" => crate::i18n::tr("ui.magic.hud.gap.crystal"),
            "ui.magic.hud.stage.altar" => crate::i18n::tr_args(
                "ui.magic.hud.gap.altar",
                &[
                    ("tier", &self.life_core_tier.to_string()),
                    ("target_tier", &self.life_core_tier_target.to_string()),
                    ("rituals", &self.high_rituals_done.to_string()),
                    ("target_rituals", &self.high_rituals_target.to_string()),
                ],
            ),
            "ui.magic.hud.stage.stable" => crate::i18n::tr_args(
                "ui.magic.hud.gap.stable",
                &[
                    ("done", &self.milestones_done.to_string()),
                    ("total", &self.milestones_total.to_string()),
                ],
            ),
            _ => crate::i18n::tr("ui.magic.hud.gap.done"),
        }
    }

    /// 生成失稳预警/停机徽标文案（正常态返回 `None`）。
    pub fn warp_badge(&self) -> Option<String> {
        let cur = self.warp_counter.to_string();
        let stop = self.warp_stop_at.to_string();
        match self.warp_alert {
            MagicWarpAlert::Normal => None,
            MagicWarpAlert::Warn => Some(crate::i18n::tr_args(
                "ui.magic.warp.badge_warn",
                &[("cur", &cur), ("stop", &stop)],
            )),
            MagicWarpAlert::Stop => Some(crate::i18n::tr_args(
                "ui.magic.warp.badge_stop",
                &[("cur", &cur), ("stop", &stop)],
            )),
        }
    }

    /// 生成顶部预警横幅文案；正常且谐场达标时返回 `None`。
    pub fn banner_text(&self) -> Option<String> {
        let cur = self.warp_counter.to_string();
        let stop = self.warp_stop_at.to_string();
        match self.warp_alert {
            MagicWarpAlert::Stop => Some(crate::i18n::tr_args(
                "ui.magic.warp.stop",
                &[("cur", &cur), ("stop", &stop)],
            )),
            MagicWarpAlert::Warn => Some(crate::i18n::tr_args(
                "ui.magic.warp.warn",
                &[("cur", &cur), ("stop", &stop)],
            )),
            MagicWarpAlert::Normal if self.field_low() => Some(crate::i18n::tr_args(
                "ui.magic.hud.field_low",
                &[("min", &self.field_low_threshold.to_string())],
            )),
            MagicWarpAlert::Normal => None,
        }
    }
}

/// 魔法主线通关结算摘要构建参数（纯展示数值，不依赖规则包）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MagicVictorySummaryInput {
    /// 首次通关结算的游戏毫秒时刻。
    pub settled_at_ms: u64,
    /// 已锁存达成的通关条件数。
    pub completed_count: u8,
    /// 通关条件总数。
    pub total_count: u8,
    /// 已完成的核心研究节点数。
    pub research_done: usize,
    /// 核心研究节点总数。
    pub research_total: usize,
    /// 已达成的主线里程碑数。
    pub milestones_done: usize,
    /// 主线里程碑总数。
    pub milestones_total: usize,
}

/// 构建供 [`crate::VictoryOverlay`] 使用的魔法玩法包通关结算数据（`VictoryTrack::Pack("magic")`）。
pub fn build_magic_victory_summary(input: MagicVictorySummaryInput) -> VictorySummary {
    VictorySummary {
        track: VictoryTrack::Pack("magic"),
        title: crate::i18n::tr("ui.magic.victory.title"),
        summary: crate::i18n::tr("ui.magic.victory.summary"),
        stats: vec![
            VictoryStat {
                label: crate::i18n::tr("ui.magic.victory.stat_time"),
                value: format_clear_time(input.settled_at_ms),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.magic.victory.stat_criteria"),
                value: format!("{} / {}", input.completed_count, input.total_count),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.magic.victory.stat_research"),
                value: format!("{} / {}", input.research_done, input.research_total),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.magic.victory.stat_milestones"),
                value: format!("{} / {}", input.milestones_done, input.milestones_total),
            },
        ],
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}
