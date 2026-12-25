//! 农牧生态主线通关里程碑的只读聚合契约与一次性结算状态。
//!
//! 五项里程碑全部以纯整数/布尔输入聚合，不跨 `mw-mod-*` 包直接依赖：
//! 1. 高阶杂交达成（作物性状总和 ≥ [`HYBRID_TRAIT_SUM_MIN`]，野生品系为 6）；
//! 2. 温室稳定运行（控制器 ≥ 3 档、至少 [`MIN_GH_STABLE_SLOTS`] 个活跃槽且水肥供给充足）；
//! 3. 功能蜂种育种达标（已培育 ≥ [`MIN_FUNCTIONAL_BEES`] 种非野生功能蜂种）；
//! 4. 基因库关键位点收录完成（所有关键位点均至少收录 1 个等位基因）；
//! 5. 多样性宴席烹饪达标（已烹调 ≥ [`MIN_FEAST_DISHES`] 种不同菜肴且含后期菜肴）。

use crate::FarmSnapshot;
use mw_genome::{Dec, Enc};

/// 高阶杂交达成所需的最少三项性状之和（野生固定为 2+2+2 = 6）。
pub const HYBRID_TRAIT_SUM_MIN: u16 = 9;
/// 温室稳定运行所需的最少活跃种植槽数。
pub const MIN_GH_STABLE_SLOTS: usize = 1;
/// 功能蜂种育种达标所需的最少非野生蜂种数。
pub const MIN_FUNCTIONAL_BEES: usize = 1;
/// 多样性宴席烹饪达标所需的最少不同菜肴种数。
pub const MIN_FEAST_DISHES: usize = 4;
/// 农牧生态主线通关里程碑总数。
pub const AGRI_MILESTONE_COUNT: u8 = 5;

/// 农田与温室侧对通关里程碑的只读贡献。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarmMilestone {
    /// 已达到高阶杂交条件。
    pub high_tier_hybrid: bool,
    /// 温室处于稳定运行状态。
    pub greenhouse_stable: bool,
    /// 田地与种子库中观测到的最高三项性状之和。
    pub best_trait_sum: u16,
    /// 温室中当前正常生长（非阻塞）的槽数。
    pub active_greenhouse_slots: usize,
    /// 温室控制器档位。
    pub greenhouse_tier: u8,
    /// 温室当前是否具备水肥供给。
    pub greenhouse_has_supply: bool,
}

impl FarmSnapshot {
    /// 导出农田与温室侧的只读里程碑状态。
    pub fn milestone(&self) -> FarmMilestone {
        let plot_best = self
            .plots
            .values()
            .map(|p| {
                u16::from(p.traits.growth) + u16::from(p.traits.fruit) + u16::from(p.traits.resist)
            })
            .max()
            .unwrap_or(0);
        let seed_best = self
            .seeds
            .keys()
            .map(|&(_, g, f, r)| u16::from(g) + u16::from(f) + u16::from(r))
            .max()
            .unwrap_or(0);
        let best_trait_sum = plot_best.max(seed_best);
        let active_greenhouse_slots = self.slots.values().filter(|(_, due)| due.is_some()).count();
        let greenhouse_has_supply =
            self.stock.fertilizer > 0 && (self.stock.water_micro > 0 || self.stock.warm_ml > 0);
        FarmMilestone {
            high_tier_hybrid: best_trait_sum >= HYBRID_TRAIT_SUM_MIN,
            greenhouse_stable: self.tier >= 3
                && active_greenhouse_slots >= MIN_GH_STABLE_SLOTS
                && greenhouse_has_supply,
            best_trait_sum,
            active_greenhouse_slots,
            greenhouse_tier: self.tier,
            greenhouse_has_supply,
        }
    }
}

/// 跨农田、畜牧、饮食、培养四域汇总的只读输入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgriVictoryInput {
    /// 农田与种子库中的最高三项性状之和。
    pub best_trait_sum: u16,
    /// 温室控制器档位。
    pub greenhouse_tier: u8,
    /// 温室当前活跃生长槽数。
    pub active_greenhouse_slots: usize,
    /// 温室水肥供给是否充足。
    pub greenhouse_has_supply: bool,
    /// 已培育的非野生功能蜂种数量。
    pub functional_bee_count: usize,
    /// 基因库已收录至少一个等位基因的关键位点数。
    pub bank_key_loci_covered: u32,
    /// 基因库关键位点总数（必须 > 0 才算完成）。
    pub bank_key_loci_total: u32,
    /// 已烹调的不同菜肴数量。
    pub distinct_dishes_cooked: usize,
    /// 已烹调的不同后期菜肴数量（`bio_cls_dish_later_1..3`）。
    pub distinct_later_dishes_cooked: usize,
}

impl AgriVictoryInput {
    /// 用农田快照填充前两项指标。
    pub fn with_farm(mut self, farm: &FarmMilestone) -> Self {
        self.best_trait_sum = farm.best_trait_sum;
        self.greenhouse_tier = farm.greenhouse_tier;
        self.active_greenhouse_slots = farm.active_greenhouse_slots;
        self.greenhouse_has_supply = farm.greenhouse_has_supply;
        self
    }
}

/// 只读的五项农牧生态通关里程碑评估报告。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgriVictoryReport {
    /// 1. 高阶杂交达成。
    pub high_tier_hybrid: bool,
    /// 2. 温室稳定运行。
    pub greenhouse_stable: bool,
    /// 3. 功能蜂种育种达标。
    pub functional_bee_bred: bool,
    /// 4. 基因库关键位点收录完成。
    pub gene_bank_key_loci: bool,
    /// 5. 多样性宴席烹饪达标。
    pub diverse_feast_cooked: bool,
}

impl AgriVictoryReport {
    /// 以布尔数组形式返回五项状态，顺序固定。
    pub fn flags(self) -> [bool; 5] {
        [
            self.high_tier_hybrid,
            self.greenhouse_stable,
            self.functional_bee_bred,
            self.gene_bank_key_loci,
            self.diverse_feast_cooked,
        ]
    }
    /// 已达成项数。
    pub fn completed_count(self) -> u8 {
        self.flags().into_iter().filter(|&b| b).count() as u8
    }
    /// 总项数。
    pub fn total_count(self) -> u8 {
        AGRI_MILESTONE_COUNT
    }
    /// 五项里程碑是否全部达成。
    pub fn all_met(self) -> bool {
        self.completed_count() == AGRI_MILESTONE_COUNT
    }
}

/// 依据四域输入评估五项农牧生态通关里程碑。
pub fn evaluate_agri_victory(input: &AgriVictoryInput) -> AgriVictoryReport {
    AgriVictoryReport {
        high_tier_hybrid: input.best_trait_sum >= HYBRID_TRAIT_SUM_MIN,
        greenhouse_stable: input.greenhouse_tier >= 3
            && input.active_greenhouse_slots >= MIN_GH_STABLE_SLOTS
            && input.greenhouse_has_supply,
        functional_bee_bred: input.functional_bee_count >= MIN_FUNCTIONAL_BEES,
        gene_bank_key_loci: input.bank_key_loci_total > 0
            && input.bank_key_loci_covered >= input.bank_key_loci_total,
        diverse_feast_cooked: input.distinct_dishes_cooked >= MIN_FEAST_DISHES
            && input.distinct_later_dishes_cooked >= 1,
    }
}

/// 通关首次触发时产生的结算事件（只触发一次）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgriVictorySettled {
    /// 首次达成的游戏毫秒时刻。
    pub settled_at_ms: u64,
    /// 达成里程碑数（固定等于 [`AGRI_MILESTONE_COUNT`]）。
    pub completed_count: u8,
}

/// 可持久化的农牧生态通关锁存状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgriVictoryState {
    /// 是否已完成一次通关结算。
    pub settled: bool,
    /// 首次通关结算的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
    /// 已锁定达成的五项里程碑（一旦达成不因后续波动回退）。
    pub latched: [bool; 5],
}

impl AgriVictoryState {
    /// 观测最新评估报告：锁定已达成项；若本次首次集齐五项则返回结算事件。
    pub fn observe(
        &mut self,
        report: &AgriVictoryReport,
        now_ms: u64,
    ) -> Option<AgriVictorySettled> {
        let flags = report.flags();
        for (slot, met) in self.latched.iter_mut().zip(flags) {
            *slot |= met;
        }
        if !self.settled && self.latched.iter().all(|&b| b) {
            self.settled = true;
            self.settled_at_ms = Some(now_ms);
            Some(AgriVictorySettled {
                settled_at_ms: now_ms,
                completed_count: AGRI_MILESTONE_COUNT,
            })
        } else {
            None
        }
    }

    /// 锁定项数。
    pub fn completed_count(&self) -> u8 {
        self.latched.into_iter().filter(|&b| b).count() as u8
    }

    /// 当前是否全部空（用于零开销持久化判断）。
    pub fn is_empty(&self) -> bool {
        !self.settled && self.settled_at_ms.is_none() && self.latched == [false; 5]
    }

    /// 以确定性二进制格式编码。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        let mut bits = 0u8;
        for (i, &b) in self.latched.iter().enumerate() {
            if b {
                bits |= 1 << i;
            }
        }
        e.u8(1)
            .u8(u8::from(self.settled))
            .u8(bits)
            .u8(u8::from(self.settled_at_ms.is_some()));
        if let Some(t) = self.settled_at_ms {
            e.u64(t);
        }
        e.finish()
    }

    /// 从二进制格式解码并校验。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(bytes);
        if d.u8()? != 1 {
            return Err("未知农牧通关状态版本".into());
        }
        let settled = match d.u8()? {
            0 => false,
            1 => true,
            _ => return Err("农牧通关标记非法".into()),
        };
        let bits = d.u8()?;
        if bits & !0b1_1111 != 0 {
            return Err("农牧里程碑位域非法".into());
        }
        let has_time = match d.u8()? {
            0 => false,
            1 => true,
            _ => return Err("农牧通关时间标记非法".into()),
        };
        let settled_at_ms = if has_time { Some(d.u64()?) } else { None };
        d.finish()?;
        let latched = std::array::from_fn(|i| (bits & (1 << i)) != 0);
        if settled && (!latched.iter().all(|&b| b) || settled_at_ms.is_none()) {
            return Err("农牧通关状态不一致".into());
        }
        Ok(Self {
            settled,
            settled_at_ms,
            latched,
        })
    }
}
