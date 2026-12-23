//! Tier 0 奇观原型规格、归一化权重、距离环门控与三维包围盒计算。

use crate::metrics::SiteMetrics;
use crate::sieve::dist_sq_i128;
use crate::weather::AgeProfile;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};

/// 奇观与活态村庄的最小中心距（格）。
pub const WONDER_VILLAGE_MIN_DIST: i64 = 192;
/// 洞穹嵌套地下石城允许生成的最小水平半径（格）。
pub const CITADEL_MIN_RADIUS: i64 = 800;
/// 古日冕共鸣石环允许生成的最小水平半径（格）。
pub const RING_MIN_RADIUS: i64 = 512;
/// 维度裂隙方尖碑允许生成的最小水平半径（格）。
pub const OBELISK_MIN_RADIUS: i64 = 1000;

/// Tier 0 四座原创特色奇观与跨维度遗构原型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum WonderArchetype {
    /// 洞穹嵌套地下石城（`r >= 800`，`y = 14..46`，直径约 `68`）。
    CavernCitadel = 0,
    /// 风蚀贸易拱门驿站（跨度 `42`，`H = 30`）。
    WindcarvedArch = 1,
    /// 古日冕共鸣石环（`r >= 512`，直径 `31`，含 6 星位基座与地下密室）。
    ResonanceRing = 2,
    /// 维度裂隙方尖碑（`r >= 1000`，基座 `17×17`，`H = 32`）。
    RiftObelisk = 3,
}

/// 纯整数折算权重：`p_eff = p_orig × (2048 / cell_orig)²`。
pub const fn wonder_p_eff_permille(p_orig: i64, cell_orig: i64) -> u64 {
    ((p_orig * 2048 * 2048) / (cell_orig * cell_orig)) as u64
}

/// 四类奇观在 `cell = 2048` 下的归一化权重表。
pub const WONDER_WEIGHTS: [u64; 4] = [
    wonder_p_eff_permille(180, 1536),
    wonder_p_eff_permille(220, 1280),
    wonder_p_eff_permille(220, 1280),
    150,
];

/// 由站点标识确定性派生的单座奇观布局参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WonderParams {
    /// 主轴是否沿 Z 方向（拱门驿站使用）。
    pub along_z: bool,
    /// 石柱随机相位（共鸣石环使用）。
    pub ring_phase: u8,
}

impl WonderParams {
    /// 按 `site_id` 与原型推导稳定参数。
    pub fn from_site_id(site_id: u64, arch: WonderArchetype) -> Self {
        let roll = |slot: u32| {
            hash3_versioned(
                1,
                site_id as i64,
                0x574E_5000 + slot,
                (site_id >> 32) as i64,
                arch as i64,
                site_id as i64,
            )
        };
        Self {
            along_z: below(roll(0), 2) == 1,
            ring_phase: below(roll(1), 6) as u8,
        }
    }
}

impl WonderArchetype {
    /// 全部四类奇观原型。
    pub const ALL: [Self; 4] = [
        Self::CavernCitadel,
        Self::WindcarvedArch,
        Self::ResonanceRing,
        Self::RiftObelisk,
    ];

    /// 由 `u16` 编号解析原型。
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::CavernCitadel),
            1 => Some(Self::WindcarvedArch),
            2 => Some(Self::ResonanceRing),
            3 => Some(Self::RiftObelisk),
            _ => None,
        }
    }

    /// 稳定字符串标识。
    pub const fn id(self) -> &'static str {
        match self {
            Self::CavernCitadel => "wonder_cavern_citadel",
            Self::WindcarvedArch => "wonder_windcarved_arch",
            Self::ResonanceRing => "wonder_resonance_ring",
            Self::RiftObelisk => "wonder_rift_obelisk",
        }
    }

    /// 归一化权重。
    pub const fn weight(self) -> u64 {
        WONDER_WEIGHTS[self as usize]
    }

    /// 是否允许结构内部保留受控熔岩暗窗。
    pub const fn allows_water(self) -> bool {
        matches!(self, Self::CavernCitadel)
    }

    /// 判定该奇观在指定中心坐标与生态指标下是否允许生成。
    pub fn is_valid_for(self, center: [i64; 2], m: &SiteMetrics) -> bool {
        let d2 = dist_sq_i128(center, [0, 0]);
        let r_sq = |r: i64| i128::from(r) * i128::from(r);
        match self {
            Self::CavernCitadel => d2 >= r_sq(CITADEL_MIN_RADIUS) && m.water_permille <= 500,
            Self::WindcarvedArch => {
                matches!(
                    m.dominant_biome,
                    Biome::RedSand | Biome::Scrub | Biome::GravelFlat
                ) && m.water_permille <= 250
            }
            Self::ResonanceRing => {
                d2 >= r_sq(RING_MIN_RADIUS)
                    && matches!(
                        m.dominant_biome,
                        Biome::LavenderHills | Biome::FlowerPlain | Biome::Meadow | Biome::Tundra
                    )
                    && m.water_permille <= 350
            }
            Self::RiftObelisk => {
                d2 >= r_sq(OBELISK_MIN_RADIUS)
                    && matches!(
                        m.dominant_biome,
                        Biome::Highland
                            | Biome::SnowRidge
                            | Biome::Tundra
                            | Biome::RedSand
                            | Biome::Scrub
                            | Biome::GravelFlat
                    )
                    && m.water_permille <= 350
            }
        }
    }
}

/// 按权重从合法候选池确定性抽选奇观原型。
pub fn select_wonder_archetype(
    seed: i64,
    site_id: u64,
    center: [i64; 2],
    m: &SiteMetrics,
) -> Option<WonderArchetype> {
    let mut pool = Vec::with_capacity(4);
    let mut total = 0u64;
    for arch in WonderArchetype::ALL {
        if arch.is_valid_for(center, m) {
            let w = arch.weight();
            pool.push((arch, w));
            total += w;
        }
    }
    if total == 0 {
        return None;
    }
    let roll = below(
        hash3_versioned(
            1,
            seed,
            0x574E_5231,
            (site_id >> 32) as i64,
            0,
            site_id as i64,
        ),
        total,
    );
    let mut acc = 0u64;
    for (arch, w) in pool {
        acc += w;
        if roll < acc {
            return Some(arch);
        }
    }
    None
}

/// 计算指定奇观原型的三维包围盒（水平严格落在 `R_max = 128` 内）。
pub fn wonder_bounds(site_id: u64, arch: WonderArchetype, anchor: [i64; 3]) -> [[i64; 3]; 2] {
    let [ax, ay, az] = anchor;
    match arch {
        WonderArchetype::CavernCitadel => [[ax - 34, 14, az - 34], [ax + 34, 46, az + 34]],
        WonderArchetype::WindcarvedArch => {
            let p = WonderParams::from_site_id(site_id, arch);
            let (hx, hz) = if p.along_z { (9, 23) } else { (23, 9) };
            [
                [ax - hx, (ay - 4).max(2), az - hz],
                [ax + hx, (ay + 30).min(248), az + hz],
            ]
        }
        WonderArchetype::ResonanceRing => [
            [ax - 17, (ay - 11).max(2), az - 17],
            [ax + 17, (ay + 15).min(248), az + 17],
        ],
        WonderArchetype::RiftObelisk => [
            [ax - 9, (ay - 4).max(2), az - 9],
            [ax + 9, (ay + 32).min(248), az + 9],
        ],
    }
}

/// 奇观风化档位：以沧桑古老为主，避免完全坍塌破坏宏伟剪影。
pub fn wonder_age_profile(site_id: u64) -> AgeProfile {
    match below(site_id ^ 0x9C4B, 3) {
        0 => AgeProfile::Weathered,
        1 => AgeProfile::Weathered,
        _ => AgeProfile::Ruined,
    }
}
