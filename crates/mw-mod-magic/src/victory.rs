//! 魔法主线通关判定与一次性结算状态。
//!
//! 五项通关条件全部以纯整数/布尔输入聚合，不依赖墙钟或外部包：
//! 1. 核心研究节点全部完成（见 `tuning::VICTORY_CORE_RESEARCHES`）；
//! 2. 谐场勘测 9 区读数达标；
//! 3. 共振晶注谐达标；
//! 4. 生质祭坛核心达 3 级且高阶仪式达标；
//! 5. 稳态运转里程碑确认且 7 类主线里程碑全部达成。

use crate::life_view::CoreView;
use crate::research::TeamResearch;
use crate::research_later::SurveyReport;
use crate::research_progress::{MilestoneTracker, StableRunTracker};
use crate::tuning::{
    MAGIC_VICTORY_CRITERIA_COUNT, VICTORY_CORE_RESEARCHES, VICTORY_HIGH_RITUAL_COUNT,
    VICTORY_LIFE_CORE_TIER, VICTORY_MIN_MILESTONES, VICTORY_MIN_SURVEYED_ZONES,
};

/// 魔法主线通关状态域标识。
pub const MAGIC_VICTORY_ID: &str = "base:magic_victory";

const SAVE_VERSION: u8 = 1;
const ALL_BITS: u8 = 0b1_1111;

/// 统计核心研究节点的（已完成数，总数）。
pub fn core_research_progress(research: &TeamResearch) -> (usize, usize) {
    let done = VICTORY_CORE_RESEARCHES
        .iter()
        .filter(|&&id| research.is_unlocked(id))
        .count();
    (done, VICTORY_CORE_RESEARCHES.len())
}

/// 聚合各魔法子系统的只读通关判定输入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MagicVictoryInput {
    /// 已完成的核心研究节点数。
    pub core_research_done: usize,
    /// 核心研究节点总数。
    pub core_research_total: usize,
    /// 已完成有效读数的谐场区数。
    pub surveyed_zones: usize,
    /// 是否已完成共振晶注谐。
    pub crystal_infused: bool,
    /// 生质祭坛核心当前最高档位。
    pub life_core_tier: u8,
    /// 已完成的高阶祭坛仪式次数。
    pub high_rituals_done: u32,
    /// 是否已达成稳态运转里程碑。
    pub stable_run_done: bool,
    /// 已达成的主线里程碑数量（共 7 项）。
    pub milestones_done: usize,
}

impl MagicVictoryInput {
    /// 从团队研究进度填入核心研究完成情况。
    pub fn with_research(mut self, research: &TeamResearch) -> Self {
        let (done, total) = core_research_progress(research);
        self.core_research_done = done;
        self.core_research_total = total;
        self
    }

    /// 从勘测报告填入有效读数区数。
    pub fn with_survey(mut self, survey: &SurveyReport) -> Self {
        self.surveyed_zones = survey.surveyed_count;
        self
    }

    /// 从生质核心视图更新最高档位。
    pub fn with_core(mut self, core: &CoreView) -> Self {
        self.life_core_tier = self.life_core_tier.max(core.tier);
        self
    }

    /// 从里程碑记录器填入已完成数。
    pub fn with_milestones(mut self, milestones: &MilestoneTracker) -> Self {
        self.milestones_done = milestones.count();
        self
    }

    /// 从稳态运转计时器填入达标状态。
    pub fn with_stable_run(mut self, stable: &StableRunTracker) -> Self {
        self.stable_run_done = stable.reached();
        self
    }
}

/// 五项魔法主线通关条件的只读评估报告。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MagicVictoryReport {
    /// 1. 核心研究节点全部完成。
    pub core_research: bool,
    /// 2. 谐场勘测 9 区达标。
    pub field_survey: bool,
    /// 3. 共振晶注谐达标。
    pub crystal_infused: bool,
    /// 4. 生质核心 3 级与高阶仪式达成。
    pub high_altar_ritual: bool,
    /// 5. 稳态运转里程碑与全部主线里程碑确认。
    pub stable_milestones: bool,
}

impl MagicVictoryReport {
    /// 按固定顺序返回五项达成标记。
    pub fn flags(self) -> [bool; 5] {
        [
            self.core_research,
            self.field_survey,
            self.crystal_infused,
            self.high_altar_ritual,
            self.stable_milestones,
        ]
    }

    /// 已达成的条件数。
    pub fn completed_count(self) -> u8 {
        self.flags().into_iter().filter(|&b| b).count() as u8
    }

    /// 总条件数。
    pub fn total_count(self) -> u8 {
        MAGIC_VICTORY_CRITERIA_COUNT
    }

    /// 五项条件是否全部达成。
    pub fn all_met(self) -> bool {
        self.completed_count() == MAGIC_VICTORY_CRITERIA_COUNT
    }
}

/// 评估五项魔法主线通关条件。
pub fn evaluate_magic_victory(input: &MagicVictoryInput) -> MagicVictoryReport {
    MagicVictoryReport {
        core_research: input.core_research_total > 0
            && input.core_research_done >= input.core_research_total,
        field_survey: input.surveyed_zones >= VICTORY_MIN_SURVEYED_ZONES,
        crystal_infused: input.crystal_infused,
        high_altar_ritual: input.life_core_tier >= VICTORY_LIFE_CORE_TIER
            && input.high_rituals_done >= VICTORY_HIGH_RITUAL_COUNT,
        stable_milestones: input.stable_run_done && input.milestones_done >= VICTORY_MIN_MILESTONES,
    }
}

/// 首次满足全部通关条件时产出的结算事件（全局只触发一次）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MagicVictorySettled {
    /// 首次通关的游戏毫秒时刻。
    pub settled_at_ms: u64,
    /// 达成的条件总数。
    pub completed_count: u8,
}

/// 供 HUD 与外部宿主读取的只读通关状态快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MagicVictorySnapshot {
    /// 是否已完成一次通关登记。
    pub settled: bool,
    /// 首次通关登记的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
    /// 五项条件的锁存标记（达成后不回退）。
    pub latched: [bool; 5],
    /// 已锁存达成的条件数。
    pub completed_count: u8,
    /// 通关条件总数。
    pub total_count: u8,
    /// 最近一次评估的即时报告。
    pub report: MagicVictoryReport,
}

/// 可持久化的魔法主线通关锁存状态机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MagicVictoryState {
    /// 是否已触发一次通关登记。
    pub settled: bool,
    /// 首次通关登记的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
    /// 五项通关条件的单调锁存标记。
    pub latched: [bool; 5],
}

impl MagicVictoryState {
    /// 观测最新评估报告：单调锁存新达成项，首次集齐全部五项时返回结算事件。
    pub fn observe(
        &mut self,
        report: &MagicVictoryReport,
        now_ms: u64,
    ) -> Option<MagicVictorySettled> {
        for (slot, met) in self.latched.iter_mut().zip(report.flags()) {
            *slot |= met;
        }
        if !self.settled && self.latched.iter().all(|&b| b) {
            self.settled = true;
            self.settled_at_ms = Some(now_ms);
            Some(MagicVictorySettled {
                settled_at_ms: now_ms,
                completed_count: MAGIC_VICTORY_CRITERIA_COUNT,
            })
        } else {
            None
        }
    }

    /// 已锁存达成的条件数。
    pub fn completed_count(&self) -> u8 {
        self.latched.into_iter().filter(|&b| b).count() as u8
    }

    /// 导出只读快照供界面与验收脚本查询。
    pub fn snapshot(&self, report: MagicVictoryReport) -> MagicVictorySnapshot {
        MagicVictorySnapshot {
            settled: self.settled,
            settled_at_ms: self.settled_at_ms,
            latched: self.latched,
            completed_count: self.completed_count(),
            total_count: MAGIC_VICTORY_CRITERIA_COUNT,
            report,
        }
    }

    /// 编码为版本化二进制字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut bits = 0u8;
        for (i, &met) in self.latched.iter().enumerate() {
            if met {
                bits |= 1 << i;
            }
        }
        let mut out = Vec::with_capacity(12);
        out.extend([SAVE_VERSION, u8::from(self.settled), bits]);
        match self.settled_at_ms {
            Some(ms) => {
                out.push(1);
                out.extend(ms.to_le_bytes());
            }
            None => out.push(0),
        }
        out
    }

    /// 解码并校验版本、位域、状态一致性与尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "魔法通关状态存档无效";
        let [SAVE_VERSION, settled_b @ (0 | 1), bits, has_time @ (0 | 1), rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        if bits & !ALL_BITS != 0 {
            return Err(BAD.into());
        }
        let settled_at_ms = match (*has_time, rest) {
            (0, []) => None,
            (1, tail) if tail.len() == 8 => Some(u64::from_le_bytes(tail.try_into().unwrap())),
            _ => return Err(BAD.into()),
        };
        let latched = std::array::from_fn(|i| (bits & (1 << i)) != 0);
        let settled = *settled_b == 1;
        let bad_settled = settled && (!latched.iter().all(|&b| b) || settled_at_ms.is_none());
        let bad_pending = !settled && (settled_at_ms.is_some() || latched.iter().all(|&b| b));
        if bad_settled || bad_pending {
            return Err("魔法通关状态不一致".into());
        }
        Ok(Self {
            settled,
            settled_at_ms,
            latched,
        })
    }
}
