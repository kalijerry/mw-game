//! 深层垂直三带常量与互斥地质域划分（v2 基础骨架）。
//!
//! 带 I（表岩溶与渗流带）、带 II（中层溶蚀与构造带）与带 III（深层承压、晶洞与热岩带）
//! 由固定整数常量界定；带 III 内按 `384..=512` 格低频二维整数场互斥划分 [`CaveZone`]，
//! 并在域界提供平滑过渡标识供冷却玄武岩与热泉使用。

use crate::hash::GENERATOR_VERSION;
use crate::lattice::Layer;

/// 带 I 距地表最小岩盖厚度：`surface - 3`。
pub const BAND1_SURFACE_MARGIN: i64 = 3;
/// 带 I 默认下界高度（山地可随 `depth = surface - y` 保持表岩溶厚度上抬）。
pub const BAND1_FLOOR_Y: i64 = 44;
/// 山地场景下带 I 向下延伸的最大相对深度。
pub const BAND1_MAX_DEPTH: i64 = 28;

/// 带 II 下界高度，衔接 `stages.rs` 中的 `DEEP_Y = 24 ± 2`。
pub const BAND2_MIN_Y: i64 = 24;
/// 带 II 上界高度。
pub const BAND2_MAX_Y: i64 = 56;

/// 带 III 下界高度。
pub const BAND3_MIN_Y: i64 = 4;
/// 带 III 上界高度。
pub const BAND3_MAX_Y: i64 = 26;

/// 热干燥域低频场（间距 448 格，落在 `384..=512` 区间；盐值位于冻结段 `0xE00..=0xEFF`）。
const ZONE_HEAT_LAYER: Layer = Layer::new(0xE01, 448, 100);
/// 构造剪切域低频场（间距 384 格，落在 `384..=512` 区间）。
const ZONE_SHEAR_LAYER: Layer = Layer::new(0xE02, 384, 100);
/// 域界平滑过渡阈值。
const TRANSITION_MARGIN: i64 = 12;

/// 地下垂直三带枚举。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerticalBand {
    /// 带 I：表岩溶与渗流带。
    Epikarst = 0,
    /// 带 II：中层溶蚀与构造带。
    Phreatic = 1,
    /// 带 III：深层承压、晶洞与热岩带。
    DeepConfined = 2,
}

/// 判断高度 `y` 是否位于指定垂直带内。带与带之间允许在交界高度处平滑衔接。
pub const fn in_band(band: VerticalBand, surface: i64, y: i64) -> bool {
    let depth = surface - y;
    match band {
        VerticalBand::Epikarst => {
            y <= surface - BAND1_SURFACE_MARGIN && (y >= BAND1_FLOOR_Y || depth <= BAND1_MAX_DEPTH)
        }
        VerticalBand::Phreatic => y >= BAND2_MIN_Y && y <= BAND2_MAX_Y,
        VerticalBand::DeepConfined => y >= BAND3_MIN_Y && y <= BAND3_MAX_Y,
    }
}

/// 返回高度 `y` 的主归属垂直带；高于带 I 顶面或低于带 III 底面时返回 `None`。
pub const fn primary_band(surface: i64, y: i64) -> Option<VerticalBand> {
    if y < BAND3_MIN_Y || y > surface - BAND1_SURFACE_MARGIN {
        None
    } else if y <= BAND3_MAX_Y {
        Some(VerticalBand::DeepConfined)
    } else if in_band(VerticalBand::Epikarst, surface, y) && y > BAND2_MAX_Y {
        Some(VerticalBand::Epikarst)
    } else if y >= BAND2_MIN_Y && y <= BAND2_MAX_Y {
        Some(VerticalBand::Phreatic)
    } else {
        Some(VerticalBand::Epikarst)
    }
}

/// 带 III 内的互斥深层地质域。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CaveZone {
    /// 高热干燥域（火山、地热、晶洞）。
    ThermalDry = 0,
    /// 高湿低洼域（承压暗河、虹吸）。
    HumidLowland = 1,
    /// 构造剪切域（深断层、盐丘）。
    TectonicShear = 2,
}

impl CaveZone {
    /// 全部深层地质域枚举值。
    pub const ALL: [CaveZone; 3] = [Self::ThermalDry, Self::HumidLowland, Self::TectonicShear];
}

/// 深层地质域采样结果，附带域界平滑过渡标识与原始整数场值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveZoneSample {
    /// 主导地质域（严格互斥）。
    pub zone: CaveZone,
    /// 是否处于任意两域交界的过渡带上。
    pub is_transition: bool,
    /// 热干燥指数（负值偏向高湿低洼，正值偏向高热干燥）。
    pub heat: i64,
    /// 构造剪切强度。
    pub shear: i64,
}

/// 采样 `(x, z)` 处的深层互斥地质域与过渡标识（纯整数、无堆分配、跨区块连续）。
pub fn sample_cave_zone(seed: i64, x: i64, z: i64) -> CaveZoneSample {
    let heat = ZONE_HEAT_LAYER.sample_versioned(GENERATOR_VERSION, seed, x, z);
    let shear = ZONE_SHEAR_LAYER.sample_versioned(GENERATOR_VERSION, seed, x, z);
    let shear_score = shear.abs() - 18;
    let abs_heat = heat.abs();

    let (zone, margin) = if shear_score > abs_heat {
        (CaveZone::TectonicShear, shear_score - abs_heat)
    } else if heat >= 0 {
        let to_humid = heat;
        let to_shear = abs_heat - shear_score;
        (CaveZone::ThermalDry, to_humid.min(to_shear))
    } else {
        let to_thermal = -heat;
        let to_shear = abs_heat - shear_score;
        (CaveZone::HumidLowland, to_thermal.min(to_shear))
    };

    CaveZoneSample {
        zone,
        is_transition: margin <= TRANSITION_MARGIN,
        heat,
        shear,
    }
}

/// 只取主导地质域的便捷查询。
pub fn cave_zone(seed: i64, x: i64, z: i64) -> CaveZone {
    sample_cave_zone(seed, x, z).zone
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn vertical_bands_match_contract_boundaries() {
        assert!(in_band(VerticalBand::DeepConfined, 80, BAND3_MIN_Y));
        assert!(in_band(VerticalBand::DeepConfined, 80, BAND3_MAX_Y));
        assert!(!in_band(VerticalBand::DeepConfined, 80, BAND3_MAX_Y + 1));

        assert!(in_band(VerticalBand::Phreatic, 80, BAND2_MIN_Y));
        assert!(in_band(VerticalBand::Phreatic, 80, BAND2_MAX_Y));
        assert!(!in_band(VerticalBand::Phreatic, 80, BAND2_MIN_Y - 1));

        assert!(in_band(VerticalBand::Epikarst, 80, 77));
        assert!(!in_band(VerticalBand::Epikarst, 80, 78));
        // 高山环境下带 I 随相对深度上抬。
        assert!(in_band(VerticalBand::Epikarst, 150, 130));
        assert!(!in_band(VerticalBand::Epikarst, 150, 40));
        assert_eq!(primary_band(80, 2), None);
        assert_eq!(primary_band(80, 12), Some(VerticalBand::DeepConfined));
    }

    #[test]
    fn cave_zones_are_deterministic_mutually_exclusive_and_transition_marked() {
        let mut seen = BTreeSet::new();
        let mut transitions = 0usize;
        for x in (-2048..=2048).step_by(96) {
            for z in (-2048..=2048).step_by(96) {
                let s = sample_cave_zone(13, x, z);
                assert_eq!(s, sample_cave_zone(13, x, z));
                seen.insert(s.zone);
                transitions += usize::from(s.is_transition);
            }
        }
        assert_eq!(seen.len(), 3, "all 3 zones must exist: {seen:?}");
        assert!(transitions > 0, "zone borders must emit transition flags");
    }
}
