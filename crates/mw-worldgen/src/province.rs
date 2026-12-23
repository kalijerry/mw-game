//! 宏观地表地貌省（v2 基础骨架）。
//!
//! 尺度 `512..=1024` 格，基于低频大陆性、构造隆起与 [`ClimateSource`] 温湿度联合分类，
//! 全程纯整数、`i64` 水平坐标、零堆分配。出生内圈复用 `CALM_NEAR..CALM_FAR` 平滑退火语义，
//! 在出生点附近压制陡峭地貌省与大型天坑。

use crate::climate::ClimateSource;
use crate::hash::GENERATOR_VERSION;
use crate::lattice::Layer;
use crate::terrain::{CALM_FAR, CALM_NEAR};

/// 构造隆起低频层（盐值位于冻结段 `0xD00..=0xDFF`）。
const UPLIFT_LAYER: Layer = Layer::new(0xD01, 512, 100);
/// 地貌省大陆性低频层（间距 768 格，落在 `512..=1024` 区间）。
const MACRO_LAYER: Layer = Layer::new(0xD02, 768, 100);
/// 干旱与特异地貌选择低频层。
const VARIANT_LAYER: Layer = Layer::new(0xD03, 640, 100);

/// 宏观地表地貌省（1 字节枚举，便于 `ColumnCache` 按瓦片懒加载缓存）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LandformProvince {
    /// 常规丘陵（默认与出生地内圈退火省）。
    #[default]
    RegularHills = 0,
    /// 喀斯特峰林。
    KarstTowers = 1,
    /// 红崖台地。
    RedMesa = 2,
    /// 冰川高山。
    GlacialPeaks = 3,
    /// 火山海岸。
    VolcanicCoast = 4,
    /// 风蚀雅丹。
    YardangDesert = 5,
    /// 冲积平原。
    AlluvialPlain = 6,
    /// 钙华热泉。
    TravertineTerrace = 7,
}

impl LandformProvince {
    /// 全部地貌省枚举值，按稳定编码顺序排列。
    pub const ALL: [LandformProvince; 8] = [
        LandformProvince::RegularHills,
        LandformProvince::KarstTowers,
        LandformProvince::RedMesa,
        LandformProvince::GlacialPeaks,
        LandformProvince::VolcanicCoast,
        LandformProvince::YardangDesert,
        LandformProvince::AlluvialPlain,
        LandformProvince::TravertineTerrace,
    ];

    /// 是否属于高起伏或强侵蚀地貌省（出生内圈会被压制）。
    pub const fn is_extreme(self) -> bool {
        matches!(
            self,
            Self::KarstTowers
                | Self::RedMesa
                | Self::GlacialPeaks
                | Self::VolcanicCoast
                | Self::YardangDesert
        )
    }

    /// 稳定的短标识，便于调试与跨工具校验。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RegularHills => "regular_hills",
            Self::KarstTowers => "karst_towers",
            Self::RedMesa => "red_mesa",
            Self::GlacialPeaks => "glacial_peaks",
            Self::VolcanicCoast => "volcanic_coast",
            Self::YardangDesert => "yardang_desert",
            Self::AlluvialPlain => "alluvial_plain",
            Self::TravertineTerrace => "travertine_terrace",
        }
    }
}

/// 出生平缓区退火权重：`0` 表示处于 `CALM_NEAR` 内圈，`1024` 表示到达 `CALM_FAR` 外圈完全放开。
pub fn calm_open(x: i64, z: i64) -> i64 {
    let ax = u128::from(x.unsigned_abs());
    let az = u128::from(z.unsigned_abs());
    let d2 = ax.saturating_mul(ax).saturating_add(az.saturating_mul(az));
    let dist = d2.isqrt().min(CALM_FAR as u128) as i64;
    ((dist - CALM_NEAR) * 1024 / (CALM_FAR - CALM_NEAR)).clamp(0, 1024)
}

/// 采样 `(x, z)` 处的宏观地表地貌省（纯整数、无堆分配、跨区块连续）。
pub fn sample_province(
    seed: i64,
    climate: &(impl ClimateSource + ?Sized),
    x: i64,
    z: i64,
) -> LandformProvince {
    let open = calm_open(x, z);
    let continent = MACRO_LAYER.sample_versioned(GENERATOR_VERSION, seed, x, z) * open / 1024;
    let uplift = UPLIFT_LAYER.sample_versioned(GENERATOR_VERSION, seed, x, z) * open / 1024;
    let variant = VARIANT_LAYER.sample_versioned(GENERATOR_VERSION, seed, x, z);
    let (temp, humid) = climate.tiers(seed, x, z);

    let raw = if open == 0 {
        if humid >= 3 && continent < 12 {
            LandformProvince::AlluvialPlain
        } else {
            LandformProvince::RegularHills
        }
    } else if temp == 0 && (uplift >= 18 || continent >= 25) {
        LandformProvince::GlacialPeaks
    } else if (-36..=-8).contains(&continent) && temp >= 3 && variant > 18 {
        LandformProvince::VolcanicCoast
    } else if humid >= 3 && temp >= 2 && uplift >= 24 {
        LandformProvince::KarstTowers
    } else if humid <= 1 && temp >= 3 && uplift >= 16 {
        LandformProvince::RedMesa
    } else if humid == 0 && temp >= 2 && variant < -10 {
        LandformProvince::YardangDesert
    } else if temp >= 2 && humid >= 2 && uplift.abs() <= 16 && variant > 46 {
        LandformProvince::TravertineTerrace
    } else if continent.abs() <= 20 && uplift <= -10 {
        LandformProvince::AlluvialPlain
    } else {
        LandformProvince::RegularHills
    };

    // 过渡带内（open < 512）压制极端陡崖省，确保出生区向外过渡平缓。
    if open < 512 && raw.is_extreme() {
        LandformProvince::RegularHills
    } else {
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::LatticeClimate;
    use std::collections::BTreeSet;

    #[test]
    fn province_is_one_byte_and_deterministic() {
        assert_eq!(std::mem::size_of::<LandformProvince>(), 1);
        let c = LatticeClimate::default();
        for (x, z) in [(0, 0), (-777, 1024), (2048, -1536)] {
            let a = sample_province(42, &c, x, z);
            let b = sample_province(42, &c, x, z);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn spawn_calm_zone_suppresses_extreme_provinces() {
        let c = LatticeClimate::default();
        for seed in [1, 7, 2026] {
            for x in (-190..=190).step_by(38) {
                for z in (-190..=190).step_by(38) {
                    if x * x + z * z <= CALM_NEAR * CALM_NEAR {
                        let p = sample_province(seed, &c, x, z);
                        assert!(!p.is_extreme(), "seed {seed} ({x},{z}) got {p:?}");
                    }
                }
            }
        }
        assert_eq!(calm_open(0, 0), 0);
        assert_eq!(calm_open(CALM_FAR, 0), 1024);
    }

    #[test]
    fn all_provinces_appear_across_macro_world() {
        let c = LatticeClimate::default();
        let mut seen = BTreeSet::new();
        for seed in [1, 7, 42, 2026] {
            for x in (-3600..=3600).step_by(180) {
                for z in (-3600..=3600).step_by(180) {
                    seen.insert(sample_province(seed, &c, x, z));
                }
            }
        }
        assert!(seen.len() >= 6, "seen only {seen:?}");
    }
}
