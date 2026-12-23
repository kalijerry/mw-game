//! Tier 2 立体地牢与地下遗构原型规格、归一化权重、距离环门控与包围盒计算。

use crate::metrics::SiteMetrics;
use crate::plan::DUNGEON_HAZARD_MIN_RADIUS;
use crate::sieve::dist_sq_i128;
use crate::weather::AgeProfile;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};

/// Tier 2 六座原创立体地牢 + 吸纳经典四层蛇形遗迹变体。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum DungeonArchetype {
    /// 多层竖井废矿地牢（`44×44×42`，3–4 层）。
    ShaftMine = 0,
    /// 淹没引水渠与沉没金库（`52×28×26`）。
    SunkenAqueduct = 1,
    /// 菌光深穴圣殿（`48×48×26`）。
    FungalSanctuary = 2,
    /// 冰裂深渊回廊（`22×56×32`，仅 `r >= 240`）。
    GlacialFissure = 3,
    /// 熔岩泵室与地热熔腔（`42×42×26`，仅 `r >= 240`）。
    VolcanicPump = 4,
    /// 流沙掩埋地下陵墓（`38×38×24`，保留 `TrapGravity`）。
    BuriedCatacomb = 5,
    /// 吸纳的经典四层 `3×3` 蛇形遗迹低权重变体（`19×19`）。
    ClassicRuin = 6,
}

/// 纯整数折算权重：`p_eff = p_orig × (256 / cell_orig)²`。
pub const fn dungeon_p_eff_permille(p_orig: i64, cell_orig: i64) -> u64 {
    ((p_orig * 256 * 256) / (cell_orig * cell_orig)) as u64
}

/// 七类 Tier 2 原型在 `cell = 256` 下的归一化权重常量表。
pub const DUNGEON_WEIGHTS: [u64; 7] = [
    dungeon_p_eff_permille(240, 384),
    dungeon_p_eff_permille(200, 448),
    dungeon_p_eff_permille(180, 512),
    dungeon_p_eff_permille(170, 512),
    dungeon_p_eff_permille(150, 512),
    dungeon_p_eff_permille(220, 384),
    18,
];

/// 由站点标识确定性派生的单座地牢参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonParams {
    /// 主轴是否沿 Z 方向（仅对称/长条型地牢使用）。
    pub along_z: bool,
    /// 废矿层数（`3..=4`）。
    pub tiers: u8,
}

impl DungeonParams {
    /// 按 `site_id` 与原型编号推导稳定参数。
    pub fn from_site_id(site_id: u64, arch: DungeonArchetype) -> Self {
        let roll = |slot: u32| {
            hash3_versioned(
                1,
                site_id as i64,
                0x444E_5000 + slot,
                (site_id >> 32) as i64,
                arch as i64,
                site_id as i64,
            )
        };
        Self {
            along_z: below(roll(0), 2) == 1,
            tiers: 3 + below(roll(1), 2) as u8,
        }
    }
}

impl DungeonArchetype {
    /// 全部七类原型。
    pub const ALL: [Self; 7] = [
        Self::ShaftMine,
        Self::SunkenAqueduct,
        Self::FungalSanctuary,
        Self::GlacialFissure,
        Self::VolcanicPump,
        Self::BuriedCatacomb,
        Self::ClassicRuin,
    ];

    /// 由 `u16` 编号解析原型。
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::ShaftMine),
            1 => Some(Self::SunkenAqueduct),
            2 => Some(Self::FungalSanctuary),
            3 => Some(Self::GlacialFissure),
            4 => Some(Self::VolcanicPump),
            5 => Some(Self::BuriedCatacomb),
            6 => Some(Self::ClassicRuin),
            _ => None,
        }
    }

    /// 稳定的字符串标识。
    pub const fn id(self) -> &'static str {
        match self {
            Self::ShaftMine => "dungeon_shaft_mine",
            Self::SunkenAqueduct => "dungeon_sunken_aqueduct",
            Self::FungalSanctuary => "dungeon_fungal_sanctuary",
            Self::GlacialFissure => "dungeon_glacial_fissure",
            Self::VolcanicPump => "dungeon_volcanic_pump",
            Self::BuriedCatacomb => "dungeon_buried_catacomb",
            Self::ClassicRuin => "dungeon_classic_ruin",
        }
    }

    /// 归一化权重。
    pub const fn weight(self) -> u64 {
        DUNGEON_WEIGHTS[self as usize]
    }

    /// 是否允许结构内部保留受控水/熔岩池。
    pub const fn allows_water(self) -> bool {
        matches!(
            self,
            Self::ShaftMine | Self::SunkenAqueduct | Self::GlacialFissure | Self::VolcanicPump
        )
    }

    /// 是否开启 `TrapGravity`（保留流沙重力塌落陷阱）。
    pub const fn has_trap_gravity(self) -> bool {
        matches!(self, Self::BuriedCatacomb)
    }

    /// 按生态、水域及距离环判定该原型是否允许生成。
    pub fn is_valid_for(self, center: [i64; 2], m: &SiteMetrics) -> bool {
        let r_min = i128::from(DUNGEON_HAZARD_MIN_RADIUS);
        let far_enough = dist_sq_i128(center, [0, 0]) >= r_min * r_min;
        match self {
            Self::ShaftMine => {
                matches!(
                    m.dominant_biome,
                    Biome::Highland | Biome::Taiga | Biome::Scrub | Biome::GravelFlat
                ) && m.water_permille <= 250
            }
            Self::SunkenAqueduct => {
                matches!(
                    m.dominant_biome,
                    Biome::Riverbank | Biome::Wetland | Biome::Rainforest
                ) || m.shoreline_dir.is_some()
                    || m.water_permille >= 150
            }
            Self::FungalSanctuary => {
                matches!(
                    m.dominant_biome,
                    Biome::SteamForest | Biome::Rainforest | Biome::Wetland | Biome::Redwood
                ) && m.water_permille <= 400
            }
            Self::GlacialFissure => {
                far_enough
                    && matches!(
                        m.dominant_biome,
                        Biome::Tundra | Biome::SnowRidge | Biome::Taiga
                    )
                    && m.water_permille <= 350
            }
            Self::VolcanicPump => {
                far_enough
                    && matches!(
                        m.dominant_biome,
                        Biome::RedSand | Biome::Scrub | Biome::Highland | Biome::SteamForest
                    )
                    && m.water_permille <= 250
            }
            Self::BuriedCatacomb => {
                matches!(m.dominant_biome, Biome::RedSand | Biome::Scrub) && m.water_permille <= 150
            }
            Self::ClassicRuin => m.water_permille <= 300,
        }
    }
}

/// 按权重从合法候选池确定性抽选地牢原型。
pub fn select_dungeon_archetype(
    seed: i64,
    site_id: u64,
    center: [i64; 2],
    m: &SiteMetrics,
) -> Option<DungeonArchetype> {
    let mut pool = Vec::with_capacity(7);
    let mut total = 0u64;
    for arch in DungeonArchetype::ALL {
        if arch.is_valid_for(center, m) {
            let bonus = match (arch, m.dominant_biome) {
                (DungeonArchetype::GlacialFissure, Biome::Tundra | Biome::SnowRidge) => 45,
                (DungeonArchetype::VolcanicPump, Biome::RedSand | Biome::SteamForest) => 40,
                (DungeonArchetype::SunkenAqueduct, Biome::Riverbank | Biome::Wetland) => 35,
                (DungeonArchetype::FungalSanctuary, Biome::SteamForest | Biome::Redwood) => 30,
                (DungeonArchetype::BuriedCatacomb, Biome::RedSand) => 35,
                (DungeonArchetype::ShaftMine, Biome::Highland | Biome::GravelFlat) => 30,
                _ => 0,
            };
            let w = arch.weight() + bonus;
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
            0x444E_5231,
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

/// 计算指定地牢原型的三维包围盒（水平严格落在 `R_max = 48` 内）。
pub fn dungeon_bounds(site_id: u64, arch: DungeonArchetype, anchor: [i64; 3]) -> [[i64; 3]; 2] {
    let p = DungeonParams::from_site_id(site_id, arch);
    let [ax, ay, az] = anchor;
    let (hx, hz, below_y, above_y) = match arch {
        DungeonArchetype::ShaftMine => (22, 22, 54, 18),
        DungeonArchetype::SunkenAqueduct => (26, 14, (ay - 26).max(24), 18),
        DungeonArchetype::FungalSanctuary => (24, 24, (ay - 16).max(32), 18),
        DungeonArchetype::GlacialFissure => (11, 28, (ay - 20).max(28), 18),
        DungeonArchetype::VolcanicPump => (21, 21, (ay - 8).max(32), 18),
        DungeonArchetype::BuriedCatacomb => (19, 19, 36, 18),
        DungeonArchetype::ClassicRuin => {
            let _ = p;
            (9, 9, 28, 18)
        }
    };
    [
        [ax - hx, (ay - below_y).max(2), az - hz],
        [ax + hx, (ay + above_y).min(248), az + hz],
    ]
}

/// 地牢风化档位：限定在 `Weathered` / `Ruined` / `Overgrown`。
pub fn dungeon_age_profile(site_id: u64) -> AgeProfile {
    match below(site_id ^ 0x5A3C, 3) {
        0 => AgeProfile::Weathered,
        1 => AgeProfile::Ruined,
        _ => AgeProfile::Overgrown,
    }
}
