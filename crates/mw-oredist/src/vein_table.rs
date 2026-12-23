//! 区域矿表可选形态原型、宿主岩与品位配置（`serde` 向后兼容扩展）。
//!
//! 缺失 `vein_table` 字段的旧版区域 JSON 仍可正常反序列化并回退既有行为。

use mw_worldgen::vein_types::VeinArchetype;
use serde::Deserialize;

/// 全部受支持的矿脉原型键名。
pub const VALID_ARCHETYPES: [&str; 9] = [
    "stratiform",
    "fault_lode",
    "porphyry_dome",
    "alluvial_placer",
    "magmatic_pipe",
    "specialty_pocket",
    "thermal_chimney",
    "orbital_clump",
    "reef_island",
];

/// 四级品位壳层目标占比配置（百分比，四项合计必须为 100）。
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GradeProfile {
    /// 蚀变围岩占比（%）。
    pub alteration_pct: u8,
    /// 贫矿占比（%）。
    pub low_pct: u8,
    /// 常规占比（%）。
    pub standard_pct: u8,
    /// 富矿核心占比（%）。
    pub rich_pct: u8,
}

impl Default for GradeProfile {
    fn default() -> Self {
        Self {
            alteration_pct: 22,
            low_pct: 36,
            standard_pct: 32,
            rich_pct: 10,
        }
    }
}

impl GradeProfile {
    /// 返回四项百分比之和。
    pub const fn sum(self) -> u16 {
        self.alteration_pct as u16
            + self.low_pct as u16
            + self.standard_pct as u16
            + self.rich_pct as u16
    }
}

/// 单个区域的可选矿脉形态、宿主约束与伴生偏置。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VeinTableConfig {
    /// 允许生成的形态原型代号列表。
    #[serde(default)]
    pub archetypes: Vec<String>,
    /// 允许的宿主岩短名列表（不含 `base:` 前缀）。
    #[serde(default)]
    pub hosts: Vec<String>,
    /// 四级品位壳层目标占比（缺省采用默认 22/36/32/10）。
    #[serde(default)]
    pub grade_profile: Option<GradeProfile>,
    /// 伴生矿权重加成（`0` 表示不加权）。
    #[serde(default)]
    pub companion_bonus_w: u32,
}

impl VeinTableConfig {
    /// 校验配置合法性，返回全部中文错误说明。
    pub fn validate(&self, region: &str) -> Vec<String> {
        let mut errs = Vec::new();
        if self.archetypes.is_empty() {
            errs.push(format!("区域 {region} vein_table.archetypes 不能为空"));
        }
        for a in &self.archetypes {
            if !VALID_ARCHETYPES.contains(&a.as_str()) {
                errs.push(format!("区域 {region} 未知矿脉原型 {a}"));
            }
        }
        if self.hosts.is_empty() {
            errs.push(format!("区域 {region} vein_table.hosts 不能为空"));
        }
        for h in &self.hosts {
            if h.is_empty()
                || !h
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            {
                errs.push(format!("区域 {region} 无效宿主岩名 {h}"));
            }
        }
        if let Some(gp) = self.grade_profile {
            if gp.sum() != 100 {
                errs.push(format!(
                    "区域 {region} vein_table.grade_profile 总和须为 100，实际 {}",
                    gp.sum()
                ));
            }
        }
        errs
    }

    /// 将字符串原型名映射为 `mw_worldgen::vein_types::VeinArchetype`（忽略轨道/浮礁特殊项）。
    pub fn worldgen_archetypes(&self) -> Vec<VeinArchetype> {
        self.archetypes
            .iter()
            .filter_map(|s| parse_archetype(s))
            .collect()
    }
}

/// 解析单个矿脉原型键名。
pub fn parse_archetype(name: &str) -> Option<VeinArchetype> {
    match name {
        "stratiform" => Some(VeinArchetype::Stratiform),
        "fault_lode" => Some(VeinArchetype::FaultLode),
        "porphyry_dome" => Some(VeinArchetype::PorphyryDome),
        "alluvial_placer" => Some(VeinArchetype::AlluvialPlacer),
        "magmatic_pipe" => Some(VeinArchetype::MagmaticPipe),
        "specialty_pocket" => Some(VeinArchetype::SpecialtyPocket),
        "thermal_chimney" => Some(VeinArchetype::ThermalChimney),
        _ => None,
    }
}
