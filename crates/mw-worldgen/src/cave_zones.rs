//! 地下垂直三带划分、宏观地质域参数与显式 `v2` 低频噪声采样。
//!
//! 全部噪声层均绑定 `version = 2`（salt `0xE01..=0xE06`）并使用纯整数运算，
//! 与 `v1` 洞穴和熔岩阶段完全隔离。

use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::lattice::Layer;

const ZONE_VERSION: u32 = 2;

/// 高热干燥域场盐值（间距 448）。
pub const SALT_ZONE_HEAT: u32 = 0xE01;
/// 高湿含水域场盐值（间距 448）。
pub const SALT_ZONE_HYDRO: u32 = 0xE02;
/// 强构造剪切域场盐值（间距 384）。
pub const SALT_ZONE_TECTONIC: u32 = 0xE03;
/// 域扭曲 X 偏移盐值（间距 192）。
pub const SALT_ZONE_WARP_X: u32 = 0xE04;
/// 域扭曲 Z 偏移盐值（间距 192）。
pub const SALT_ZONE_WARP_Z: u32 = 0xE05;
/// 局域 `deep_y` 转换线盐值（范围 `22..=26`）。
pub const SALT_ZONE_DEEP_Y: u32 = 0xE06;
/// 地下特色洞穴生态选择盐值（`version = 2`）。
pub const SALT_ZONE_BIOME_ROLL: u32 = 0xE07;
/// 地表地下入口线索散布盐值（`version = 2`）。
pub const SALT_ZONE_SURFACE_CLUE: u32 = 0xE08;
/// 深暗古城宏区域锚点盐值（`version = 2`）。
pub const SALT_ZONE_CITY_ANCHOR: u32 = 0xE09;

const LAYER_HEAT: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_HEAT, 448, 100);
const LAYER_HYDRO: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_HYDRO, 448, 100);
const LAYER_TECTONIC: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_TECTONIC, 384, 100);
const LAYER_WARP_X: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_WARP_X, 192, 48);
const LAYER_WARP_Z: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_WARP_Z, 192, 48);
const LAYER_DEEP_Y: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_DEEP_Y, 384, 2);

/// 地下垂直三带。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveZone {
    /// 表岩溶渗流带：`surface - y <= 28` 或 `y >= 56`。
    Epikarst = 0,
    /// 中层溶蚀构造带：`deep_y <= y < 56` 且 `surface - y > 28`。
    MidKarst = 1,
    /// 深层宏观域：`y < deep_y`（`y <= 0` 恒保留基岩）。
    Deep = 2,
}

/// 深层宏观地质域分类。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeepDomain {
    /// 高热干燥火山域（`heat >= 55`）。
    Volcanic,
    /// 高湿承压含水域（`hydro >= 45`）。
    Aquifer,
    /// 强构造剪切域（`tectonic >= 40`）。
    Tectonic,
    /// 中性过渡域。
    Neutral,
}

/// 坐标处的地下宏观地质域参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneParams {
    /// 热场强度，`[-100, 100]`，`>= 55` 为高热干燥域。
    pub heat: i16,
    /// 含水场强度，`[-100, 100]`，`>= 45` 为高湿含水域。
    pub hydro: i16,
    /// 构造剪切场强度，`[-100, 100]`，`>= 40` 为强构造域。
    pub tectonic: i16,
    /// 局域深层转换高度，`22..=26`。
    pub deep_y: i16,
}

impl ZoneParams {
    /// 按 `version = 2` 低频域场采样 `(x, z)` 处的地质域参数。
    pub fn sample(seed: i64, x: i64, z: i64) -> Self {
        let wx = x.saturating_add(LAYER_WARP_X.sample(seed, x, z));
        let wz = z.saturating_add(LAYER_WARP_Z.sample(seed, x, z));
        Self {
            heat: LAYER_HEAT.sample(seed, wx, wz).clamp(-100, 100) as i16,
            hydro: LAYER_HYDRO.sample(seed, wx, wz).clamp(-100, 100) as i16,
            tectonic: LAYER_TECTONIC.sample(seed, wx, wz).clamp(-100, 100) as i16,
            deep_y: (24 + LAYER_DEEP_Y.sample(seed, wx, wz)).clamp(22, 26) as i16,
        }
    }
}

/// 依据地质域参数计算垂直三带归属。
pub const fn zone_at(surface: i64, y: i64, p: ZoneParams) -> CaveZone {
    if y < p.deep_y as i64 {
        CaveZone::Deep
    } else if surface.saturating_sub(y) <= 28 || y >= 56 {
        CaveZone::Epikarst
    } else {
        CaveZone::MidKarst
    }
}

/// 由地质域参数选取主导深层宏观域；无阈值命中时返回 [`DeepDomain::Neutral`]。
pub const fn dominant_deep_domain(p: ZoneParams) -> DeepDomain {
    let candidates = [
        (DeepDomain::Volcanic, p.heat - 55),
        (DeepDomain::Aquifer, p.hydro - 45),
        (DeepDomain::Tectonic, p.tectonic - 40),
    ];
    let (mut best, mut score, mut i) = (DeepDomain::Neutral, -1_i16, 0);
    while i < candidates.len() {
        let (domain, excess) = candidates[i];
        if excess >= 0 && excess > score {
            best = domain;
            score = excess;
        }
        i += 1;
    }
    best
}

/// 六大地下特色洞穴生态（均受温度、湿度、地表气候与深度带确定性驱动）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaveBiome {
    /// 繁茂洞窟：高湿浅中层，粘土浅池、苔藓、孢子花、发光浆果垂藤与垂滴叶。
    Lush = 0,
    /// 钟乳溶洞：温湿溶蚀带，可竖向拼接的钟乳/石笋与滴落水源。
    Dripstone = 1,
    /// 晶洞密室：玄武岩与方解石外壳、晶簇母岩与 4 阶段发光晶簇。
    Geode = 2,
    /// 深暗洞窟：深层低热静音域，魂页岩、振动传感与古城遗址。
    DeepDark = 3,
    /// 硫磺洞窟：高热域，硫岩、朱砂石、硫晶刺与强效硫池。
    Sulfur = 4,
    /// 冰晶洞窟：寒冷群系地下，浮冰、方解石、最长 5 格冰锥、冰晶簇与脆冰。
    IceCrystal = 5,
}

impl CaveBiome {
    /// 全部六种特色洞穴生态。
    pub const ALL: [Self; 6] = [
        Self::Lush,
        Self::Dripstone,
        Self::Geode,
        Self::DeepDark,
        Self::Sulfur,
        Self::IceCrystal,
    ];

    /// 稳定的英文短名标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Lush => "lush",
            Self::Dripstone => "dripstone",
            Self::Geode => "geode",
            Self::DeepDark => "deep_dark",
            Self::Sulfur => "sulfur",
            Self::IceCrystal => "ice_crystal",
        }
    }

    /// 生态中文显示名。
    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::Lush => "繁茂洞窟",
            Self::Dripstone => "钟乳溶洞",
            Self::Geode => "晶洞密室",
            Self::DeepDark => "深暗洞窟",
            Self::Sulfur => "硫磺洞窟",
            Self::IceCrystal => "冰晶洞窟",
        }
    }
}

/// 指向地下特色洞穴入口的地表线索。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceClue {
    /// 繁茂洞窟上方地表的杜鹃灌丛/杜鹃树线索。
    AzaleaTree,
    /// 硫磺洞窟上方地表的硫泉线索。
    SulfurSpring,
}

/// 依据地质域参数、地表是否寒冷、深度与坐标确定性划分六大地下洞穴生态。
pub fn cave_biome_at(
    seed: i64,
    cold_surface: bool,
    surface: i64,
    y: i64,
    p: ZoneParams,
    x: i64,
    z: i64,
) -> CaveBiome {
    let zone = zone_at(surface, y, p);
    let roll = below(
        hash3_versioned(
            ZONE_VERSION,
            seed,
            SALT_ZONE_BIOME_ROLL,
            x >> 4,
            y >> 4,
            z >> 4,
        ),
        100,
    );
    if roll < 6 && matches!(zone, CaveZone::MidKarst | CaveZone::Deep) {
        return CaveBiome::Geode;
    }
    if cold_surface && zone != CaveZone::Deep {
        return CaveBiome::IceCrystal;
    }
    if p.heat >= 40 {
        return CaveBiome::Sulfur;
    }
    if zone == CaveZone::Deep && p.heat < 20 {
        return CaveBiome::DeepDark;
    }
    if p.hydro >= 35 {
        return CaveBiome::Lush;
    }
    CaveBiome::Dripstone
}

/// 依据地表气候与地下域参数确定性给出地表线索（杜鹃树 / 地表硫泉）。
pub fn surface_clue_at(seed: i64, cold_surface: bool, x: i64, z: i64) -> Option<SurfaceClue> {
    if cold_surface {
        return None;
    }
    let roll = below(
        hash2_versioned(ZONE_VERSION, seed, SALT_ZONE_SURFACE_CLUE, x, z),
        256,
    );
    if roll != 0 {
        return None;
    }
    let p = ZoneParams::sample(seed, x, z);
    if p.heat >= 40 {
        Some(SurfaceClue::SulfurSpring)
    } else if p.hydro >= 35 {
        Some(SurfaceClue::AzaleaTree)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_deterministic_bounded_and_covers_all_domains() {
        let (mut v, mut a, mut t, mut n) = (false, false, false, false);
        for gz in -10..=10 {
            for gx in -10..=10 {
                let (x, z) = (gx * 192 + 37, gz * 192 - 53);
                let p = ZoneParams::sample(42, x, z);
                assert_eq!(p, ZoneParams::sample(42, x, z));
                assert!((-100..=100).contains(&p.heat));
                assert!((-100..=100).contains(&p.hydro));
                assert!((-100..=100).contains(&p.tectonic));
                assert!((22..=26).contains(&p.deep_y));
                match dominant_deep_domain(p) {
                    DeepDomain::Volcanic => v = true,
                    DeepDomain::Aquifer => a = true,
                    DeepDomain::Tectonic => t = true,
                    DeepDomain::Neutral => n = true,
                }
            }
        }
        assert!(v && a && t && n, "missing domain: {v} {a} {t} {n}");
    }

    #[test]
    fn zone_at_boundaries() {
        let p = ZoneParams {
            heat: 0,
            hydro: 0,
            tectonic: 0,
            deep_y: 24,
        };
        assert_eq!(zone_at(64, -4, p), CaveZone::Deep);
        assert_eq!(zone_at(64, 0, p), CaveZone::Deep);
        assert_eq!(zone_at(64, 23, p), CaveZone::Deep);
        assert_eq!(zone_at(64, 24, p), CaveZone::MidKarst);
        assert_eq!(zone_at(64, 35, p), CaveZone::MidKarst);
        assert_eq!(zone_at(64, 36, p), CaveZone::Epikarst);
        assert_eq!(zone_at(100, 56, p), CaveZone::Epikarst);
        assert_eq!(zone_at(40, 24, p), CaveZone::Epikarst);
    }
}
