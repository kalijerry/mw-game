//! 农牧生态玩法包进度 HUD 只读展示模型、折叠小卡与通关结算摘要构建器。
//!
//! 本模块不依赖任何玩法规则包（`mw-mod-farm` / `mw-mod-culture` / `mw-mod-diet`），
//! 只消费宿主传入的只读快照并输出 `DrawList`，复用 [`crate::VictoryOverlay`]
//! （`VictoryTrack::Pack("bio")`）。

mod draw;
#[cfg(test)]
mod tests;

pub use draw::draw_bio_card;

use crate::mainline::format_clear_time;
use crate::victory_overlay::{VictoryStat, VictorySummary, VictoryTrack};

/// 高阶杂交达成所需的最少三项性状之和（与 `mw-mod-farm::victory` 对齐）。
pub const BIO_HYBRID_TRAIT_SUM_MIN: u16 = 9;
/// 农牧生态通关里程碑总数。
pub const BIO_MILESTONE_COUNT: u8 = 5;
/// 多样性宴席烹饪达标所需的最少不同菜肴种数。
pub const BIO_MIN_FEAST_DISHES: usize = 4;

/// 农牧育种、温室、培养基因库与饮食营养进度的纯只读展示快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BioHudView {
    /// 是否存在可供展示的农牧生态进度。
    pub active: bool,
    /// 田地与种子库中的最高三项性状之和。
    pub best_trait_sum: u16,
    /// 温室控制器档位。
    pub greenhouse_tier: u8,
    /// 温室中当前活跃生长（非阻塞）的槽数。
    pub active_greenhouse_slots: usize,
    /// 温室当前是否具备水肥供给。
    pub greenhouse_has_supply: bool,
    /// 已培育的非野生功能蜂种数量。
    pub functional_bee_count: usize,
    /// 基因库已收录至少一个等位基因的关键位点数。
    pub bank_key_loci_covered: u32,
    /// 基因库关键位点总数。
    pub bank_key_loci_total: u32,
    /// 已烹调的不同菜肴数量。
    pub distinct_dishes_cooked: usize,
    /// 已烹调的不同后期菜肴数量。
    pub distinct_later_dishes_cooked: usize,
    /// 当前最高饮食多样性档位（`0..=3`）。
    pub variety_tier: u8,
    /// 是否已达成四类营养均衡（均 ≥ 50）。
    pub nutrients_balanced: bool,
    /// 五项已锁存里程碑：`[高阶杂交, 温室稳定, 功能蜂种, 基因库收录, 多样性宴席]`。
    pub milestones_latched: [bool; 5],
    /// 是否已完成农牧生态通关结算。
    pub settled: bool,
    /// 首次通关结算的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
    /// 进度卡片当前是否折叠为单行标题条。
    pub collapsed: bool,
}

impl BioHudView {
    /// 返回已达成的农牧里程碑项数（`0..=5`）。
    pub fn completed_count(&self) -> u8 {
        self.milestones_latched.into_iter().filter(|&b| b).count() as u8
    }

    /// 返回农牧里程碑总项数（固定为 5）。
    pub fn total_count(&self) -> u8 {
        BIO_MILESTONE_COUNT
    }

    /// 返回五项里程碑是否全部达成。
    pub fn all_met(&self) -> bool {
        self.completed_count() == BIO_MILESTONE_COUNT
    }

    /// 温室档位已达标但当前缺少水肥供给时返回 `true`。
    pub fn greenhouse_supply_blocked(&self) -> bool {
        self.greenhouse_tier >= 3 && !self.greenhouse_has_supply
    }
}

/// 构建供 [`crate::VictoryOverlay`] 使用的农牧生态通关结算摘要。
pub fn build_bio_victory_summary(view: &BioHudView) -> VictorySummary {
    let mut stats = Vec::with_capacity(5);
    if let Some(ms) = view.settled_at_ms {
        stats.push(VictoryStat {
            label: crate::i18n::tr("ui.bio.stat_clear_time"),
            value: format_clear_time(ms),
        });
    }
    stats.push(VictoryStat {
        label: crate::i18n::tr("ui.bio.stat_milestones"),
        value: format!("{}/{}", view.completed_count(), BIO_MILESTONE_COUNT),
    });
    stats.push(VictoryStat {
        label: crate::i18n::tr("ui.bio.stat_traits"),
        value: format!("{}/{}", view.best_trait_sum, BIO_HYBRID_TRAIT_SUM_MIN),
    });
    stats.push(VictoryStat {
        label: crate::i18n::tr("ui.bio.stat_gene_bank"),
        value: format!(
            "{}/{}",
            view.bank_key_loci_covered, view.bank_key_loci_total
        ),
    });
    stats.push(VictoryStat {
        label: crate::i18n::tr("ui.bio.stat_dishes"),
        value: format!(
            "{} ({})",
            view.distinct_dishes_cooked, view.distinct_later_dishes_cooked
        ),
    });

    VictorySummary {
        track: VictoryTrack::Pack("bio"),
        title: crate::i18n::tr("ui.bio.victory_title"),
        summary: crate::i18n::tr("ui.bio.victory_summary"),
        stats,
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}
