//! 谐质研究二期与图鉴查询宿主封装，接入 `magic_essence_research_2` 与图鉴视图。
//!
//! 涵盖：谐场勘测仪 9 区读数、共振晶稳定度与启动校验、团队解锁集合映射及图鉴可见性查询。

use crate::research::TeamResearch;
use crate::tuning::{
    CRYSTAL_REQUIRED_STABILITY, GROW_MIN_FIELD_PCT, SURVEY_ZONE_COUNT, VICTORY_CORE_RESEARCHES,
};
use mw_magic::magic_essence_research_2::{
    crystal_need, crystal_stability, start_crystal, survey, Unlocks, ZoneReading, SURVEYOR_ENERGY,
};
use mw_magic::magic_essence_research_later::{guide_view, GuideEntry, GuideState};
use mw_magic::{stability, Infusion, Spectrum, Stability, Zone, MAX_SIDE};
use std::collections::BTreeSet;

/// 谐场勘测仪一次 9 区扫描的只读报告。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurveyReport {
    /// 所在区（下标 4）与相邻 8 区的读数；无谐场区域为 `None`。
    pub readings: [Option<ZoneReading>; SURVEY_ZONE_COUNT],
    /// 实际读到谐场的区域数（0..=9）。
    pub surveyed_count: usize,
    /// 达到正常生长占比下限的区域数。
    pub growing_count: usize,
    /// 本次读数耗能。
    pub energy_cost: u64,
}

impl SurveyReport {
    /// 返回所在中心区（下标 4）读数。
    pub fn center(&self) -> Option<ZoneReading> {
        self.readings[4]
    }

    /// 9 个区域是否全部存在有效谐场读数。
    pub fn all_nine_present(&self) -> bool {
        self.surveyed_count == SURVEY_ZONE_COUNT
    }
}

/// 读取所在区与相邻 8 区的谐场数据并统计可生长区数。
pub fn read_nine_zones(zones: &[Option<&Zone>; SURVEY_ZONE_COUNT]) -> SurveyReport {
    let readings = survey(zones);
    let surveyed_count = readings.iter().filter(|z| z.is_some()).count();
    let growing_count = readings
        .iter()
        .flatten()
        .filter(|z| {
            z.cap > 0
                && u128::from(z.cur) * 100 >= u128::from(z.cap) * u128::from(GROW_MIN_FIELD_PCT)
        })
        .count();
    SurveyReport {
        readings,
        surveyed_count,
        growing_count,
        energy_cost: SURVEYOR_ENERGY,
    }
}

/// 返回共振晶的注谐谐质清单。
pub fn crystal_requirements() -> Spectrum {
    crystal_need()
}

/// 按规则库默认共振晶稳定度要求校验副底座摆放。
pub fn check_crystal_layout(side: &[Option<&str>; MAX_SIDE]) -> Stability {
    crystal_stability(side)
}

/// 按宿主 `tuning::CRYSTAL_REQUIRED_STABILITY` 校验副底座摆放。
pub fn check_crystal_stability_min(side: &[Option<&str>; MAX_SIDE]) -> Stability {
    stability(side, CRYSTAL_REQUIRED_STABILITY)
}

/// 启动共振晶注谐；稳定度不足时返回缺口且不创建进度。
pub fn begin_crystal_infusion(side: &[Option<&str>; MAX_SIDE]) -> Result<Infusion, Stability> {
    start_crystal(side)
}

/// 由团队研究存档投影为 `magic_essence_research_2::Unlocks` 集合。
pub fn unlocks_from_research(research: &TeamResearch) -> Unlocks {
    let mut unlocks = Unlocks::default();
    for id in research.research.unlocked() {
        unlocks.grant(id);
    }
    unlocks
}

/// 查询对象尚缺的研究项（字典序去重）。
pub fn missing_for_unlocks<'a>(unlocks: &Unlocks, requires: &[&'a str]) -> Vec<&'a str> {
    unlocks.missing(requires)
}

/// 按已解锁研究与已登记样本计算图鉴条目可见性。
pub fn guide_states(
    entries: &[GuideEntry],
    unlocks: &Unlocks,
    samples: &BTreeSet<String>,
) -> Vec<(String, GuideState)> {
    guide_view(entries, unlocks, samples)
}

/// 直接由团队研究进度计算图鉴条目可见性。
pub fn guide_states_for_team(
    entries: &[GuideEntry],
    research: &TeamResearch,
) -> Vec<(String, GuideState)> {
    let unlocks = unlocks_from_research(research);
    let samples: BTreeSet<String> = research.research.samples().keys().cloned().collect();
    guide_view(entries, &unlocks, &samples)
}

/// 构造默认核心研究图鉴条目列表。
pub fn default_guide_entries() -> Vec<GuideEntry> {
    VICTORY_CORE_RESEARCHES
        .iter()
        .map(|&r| GuideEntry {
            id: format!("guide:{r}"),
            research: Some(r.to_owned()),
            sample: None,
        })
        .collect()
}
