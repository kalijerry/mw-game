#![warn(missing_docs)]
//! 跨玩法包协同试点表：可选加速与节能替代催化配方（纯数据声明，不改变玩法包依赖方向）。
//!
//! 所有条目均须满足 `optional == true`：缺少对应玩法包或处于纯工业模式时，
//! 主线工业配方仍可 100% 独立完成，不存在任何强制跨包阻断。

use std::collections::BTreeSet;

/// 工时加速百分比上限（不含 0，单位为整数百分点）。
pub const MAX_SPEED_BONUS_PCT: u16 = 100;

/// 节能百分比上限（允许为 0，单位为整数百分点）。
pub const MAX_ENERGY_SAVE_PCT: u16 = 80;

/// 提供可选催化输入物品的玩法包来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SynergySource {
    /// 魔法玩法包（精华与草本蒸馏产物）。
    Magic,
    /// 生物/种植玩法包（菌株酶与孢子采集产物）。
    Bio,
    /// 远征与外域玩法包（定频晶振与外域晶体）。
    Expedition,
    /// 养殖与蜂业玩法包（蜂胶与琥珀蜂巢等）。
    Husbandry,
}

impl SynergySource {
    /// 全部玩法包来源枚举，便于遍历校验与统计。
    pub const ALL: [Self; 4] = [Self::Magic, Self::Bio, Self::Expedition, Self::Husbandry];
}

/// 单条跨玩法包可选协同加速/节能催化声明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SynergyEntry {
    /// 协同条目的唯一稳定标识。
    pub id: &'static str,
    /// 提供替代催化物的玩法包来源。
    pub source: SynergySource,
    /// 可选替代催化输入的物品键（不含命名空间前缀）。
    pub catalyst_item: &'static str,
    /// 受增益的目标工业产物键（不含命名空间前缀）。
    pub output_key: &'static str,
    /// 工时加速百分比（范围 `1..=MAX_SPEED_BONUS_PCT`）。
    pub speed_bonus_pct: u16,
    /// 能耗降低百分比（范围 `0..=MAX_ENERGY_SAVE_PCT`）。
    pub energy_save_pct: u16,
    /// 是否为非强制可选协同；正式表内必须恒为 `true`。
    pub optional: bool,
    /// 面向玩家/文档的简短中文说明。
    pub summary: &'static str,
}

/// 协同表校验失败原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SynergyValidationError {
    /// 出现强制依赖条目，会阻断纯工业或零玩法包模式。
    MandatoryEntry(&'static str),
    /// 必填标识或物品键为空或仅含空白。
    EmptyField(&'static str, &'static str),
    /// 加速百分比超出 `1..=MAX_SPEED_BONUS_PCT`。
    SpeedBonusOutOfRange(&'static str, u16),
    /// 节能百分比超出 `0..=MAX_ENERGY_SAVE_PCT`。
    EnergySaveOutOfRange(&'static str, u16),
    /// 存在重复的条目标识。
    DuplicateId(&'static str),
    /// 存在重复的 `(source, catalyst_item, output_key)` 组合。
    DuplicatePair(&'static str),
}

macro_rules! syn_entry {
    ($id:literal, $src:ident, $cat:literal, $out:literal, $spd:expr, $save:expr, $sum:literal) => {
        SynergyEntry {
            id: $id,
            source: SynergySource::$src,
            catalyst_item: $cat,
            output_key: $out,
            speed_bonus_pct: $spd,
            energy_save_pct: $save,
            optional: true,
            summary: $sum,
        }
    };
}

/// 首批跨玩法包可选协同试点表（全部 `optional: true`）。
pub const CROSS_PACK_SYNERGIES: &[SynergyEntry] = &[
    syn_entry!(
        "magic_flow_t6",
        Magic,
        "essence_flow",
        "catalyst_precursor_t6",
        25,
        15,
        "流动精华加速六级催化前体调配。"
    ),
    syn_entry!(
        "magic_blaze_t7",
        Magic,
        "essence_blaze",
        "catalyst_precursor_t7",
        20,
        10,
        "炽焰精华缩短七级催化前体工时。"
    ),
    syn_entry!(
        "magic_herb_regen",
        Magic,
        "herb_extract",
        "catalyst_regen_agent",
        15,
        20,
        "草本提取液降低再生剂能耗。"
    ),
    syn_entry!(
        "bio_enzyme_t6",
        Bio,
        "strain_enzyme",
        "catalyst_precursor_t6",
        30,
        20,
        "菌株酶加速并节能六级前体合成。"
    ),
    syn_entry!(
        "bio_spore_regen",
        Bio,
        "specialty_near_spore_bloom",
        "catalyst_regen_agent",
        18,
        12,
        "孢子花副产物加快再生剂回收。"
    ),
    syn_entry!(
        "exp_reef_alloy",
        Expedition,
        "specialty_reef_crystal",
        "catalyst_alloy_ingot",
        25,
        15,
        "晶礁样本缩短催化合金熔炼周期。"
    ),
    syn_entry!(
        "exp_freq_ctrl_t6",
        Expedition,
        "part_freq_crystal",
        "control_board_t6",
        20,
        10,
        "外域定频晶振加快六级控制板校准。"
    ),
    syn_entry!(
        "hus_propolis_alloy",
        Husbandry,
        "propolis",
        "catalyst_alloy_ingot",
        15,
        18,
        "蜂胶涂层降低催化合金冶炼能耗。"
    ),
    syn_entry!(
        "hus_amber_casing_t6",
        Husbandry,
        "comb_amber",
        "casing_t6",
        15,
        12,
        "琥珀蜂巢树脂缩短六级壳体固化工时。"
    ),
];

/// 查询作用于指定工业产物键的全部可选跨包协同条目。
pub fn synergies_for_output(output_key: &str) -> Vec<&'static SynergyEntry> {
    CROSS_PACK_SYNERGIES
        .iter()
        .filter(|e| e.output_key == output_key)
        .collect()
}

/// 查询来自指定玩法包来源的全部可选协同条目。
pub fn synergies_from_pack(source: SynergySource) -> Vec<&'static SynergyEntry> {
    CROSS_PACK_SYNERGIES
        .iter()
        .filter(|e| e.source == source)
        .collect()
}

/// 校验正式协同表 [`CROSS_PACK_SYNERGIES`] 的完整性与非强制约束。
pub fn validate_synergies() -> Result<(), SynergyValidationError> {
    validate_entries(CROSS_PACK_SYNERGIES)
}

/// 校验任意协同条目切片，供正式表与单元测试复用。
pub fn validate_entries(entries: &[SynergyEntry]) -> Result<(), SynergyValidationError> {
    let (mut ids, mut pairs) = (BTreeSet::new(), BTreeSet::new());
    for e in entries {
        for (field, val) in [
            ("id", e.id),
            ("catalyst_item", e.catalyst_item),
            ("output_key", e.output_key),
        ] {
            if val.trim().is_empty() {
                return Err(SynergyValidationError::EmptyField(e.id, field));
            }
        }
        if !e.optional {
            return Err(SynergyValidationError::MandatoryEntry(e.id));
        }
        if e.speed_bonus_pct == 0 || e.speed_bonus_pct > MAX_SPEED_BONUS_PCT {
            return Err(SynergyValidationError::SpeedBonusOutOfRange(
                e.id,
                e.speed_bonus_pct,
            ));
        }
        if e.energy_save_pct > MAX_ENERGY_SAVE_PCT {
            return Err(SynergyValidationError::EnergySaveOutOfRange(
                e.id,
                e.energy_save_pct,
            ));
        }
        if !ids.insert(e.id) {
            return Err(SynergyValidationError::DuplicateId(e.id));
        }
        if !pairs.insert((e.source, e.catalyst_item, e.output_key)) {
            return Err(SynergyValidationError::DuplicatePair(e.id));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SynergyValidationError as E, *};

    fn sample() -> SynergyEntry {
        syn_entry!(
            "t1",
            Magic,
            "essence_flow",
            "catalyst_precursor_t6",
            20,
            10,
            "测试。"
        )
    }

    #[test]
    fn table_valid_optional_and_covers_all_sources() {
        assert_eq!(validate_synergies(), Ok(()));
        assert!(!CROSS_PACK_SYNERGIES.is_empty());
        assert!(CROSS_PACK_SYNERGIES.iter().all(|e| e.optional));
        for src in SynergySource::ALL {
            let list = synergies_from_pack(src);
            assert!(!list.is_empty());
            assert!(list.iter().all(|e| e.source == src && e.optional));
        }
    }

    #[test]
    fn query_by_output_filters_accurately() {
        let t6 = synergies_for_output("catalyst_precursor_t6");
        assert_eq!(t6.len(), 2);
        assert!(t6.iter().any(|e| e.source == SynergySource::Magic));
        assert!(t6.iter().any(|e| e.source == SynergySource::Bio));
        assert!(synergies_for_output("nonexistent_output").is_empty());
    }

    #[test]
    fn validate_rejects_invalid_entries() {
        let bad = |f: fn(&mut SynergyEntry), want: E| {
            let mut e = sample();
            f(&mut e);
            assert_eq!(validate_entries(&[e]), Err(want));
        };
        bad(|e| e.optional = false, E::MandatoryEntry("t1"));
        bad(|e| e.speed_bonus_pct = 0, E::SpeedBonusOutOfRange("t1", 0));
        let over_s = MAX_SPEED_BONUS_PCT + 1;
        bad(
            |e| e.speed_bonus_pct = MAX_SPEED_BONUS_PCT + 1,
            E::SpeedBonusOutOfRange("t1", over_s),
        );
        let over_e = MAX_ENERGY_SAVE_PCT + 1;
        bad(
            |e| e.energy_save_pct = MAX_ENERGY_SAVE_PCT + 1,
            E::EnergySaveOutOfRange("t1", over_e),
        );
        bad(
            |e| e.catalyst_item = " ",
            E::EmptyField("t1", "catalyst_item"),
        );
        let a = sample();
        assert_eq!(validate_entries(&[a, a]), Err(E::DuplicateId("t1")));
        let mut b = sample();
        b.id = "t2";
        assert_eq!(validate_entries(&[a, b]), Err(E::DuplicatePair("t2")));
    }
}
