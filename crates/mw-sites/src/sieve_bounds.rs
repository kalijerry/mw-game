//! 站点层级适建性判定与紧凑三维包围盒辅助函数（供 [`crate::sieve`] 使用）。

use crate::dungeons::{dungeon_bounds, DungeonArchetype};
use crate::huts::HutArchetype;
use crate::metrics::SiteMetrics;
use crate::plan::Tier;
use crate::towers::{tower_bounds, TowerArchetype};
use crate::villages::{village_bounds, VillageArchetype};
use crate::wonders::{wonder_bounds, WonderArchetype};
use mw_worldgen::terrain::SEA_LEVEL;

/// 按层级判定地形适建性是否达标。
pub(crate) fn is_suitable(tier: Tier, m: &SiteMetrics) -> bool {
    match tier {
        Tier::Wonder => m.water_permille <= 500 && m.relief <= 48 && m.min_h >= 40,
        Tier::Village => {
            m.water_permille <= 350 && m.relief <= 26 && m.max_step <= 16 && m.mean_h >= SEA_LEVEL
        }
        Tier::Tower => m.water_permille <= 400 && m.relief <= 28 && m.mean_h >= SEA_LEVEL - 2,
        Tier::Dungeon => m.water_permille <= 600 && m.relief <= 32 && m.mean_h >= SEA_LEVEL - 10,
        Tier::Outpost => m.water_permille <= 780 && m.relief <= 16 && m.mean_h >= SEA_LEVEL - 1,
    }
}

/// 各层级的紧凑原型三维包围盒（实际几何始终落在 `bounds` 内且不超过 `R_max`）。
pub(crate) fn proto_bounds(
    site_id: u64,
    tier: Tier,
    archetype: u16,
    anchor: [i64; 3],
) -> [[i64; 3]; 2] {
    if tier == Tier::Wonder {
        if let Some(arch) = WonderArchetype::from_u16(archetype) {
            return wonder_bounds(site_id, arch, anchor);
        }
    }
    if tier == Tier::Outpost {
        if let Some(arch) = HutArchetype::from_u16(archetype) {
            let (hx, hz, below_y, above_y) = arch.extents();
            return [
                [anchor[0] - hx, (anchor[1] - below_y).max(2), anchor[2] - hz],
                [
                    anchor[0] + hx,
                    (anchor[1] + above_y).min(248),
                    anchor[2] + hz,
                ],
            ];
        }
    }
    if tier == Tier::Tower {
        if let Some(arch) = TowerArchetype::from_u16(archetype) {
            return tower_bounds(site_id, arch, anchor);
        }
    }
    if tier == Tier::Village {
        if let Some(arch) = VillageArchetype::from_u16(archetype) {
            return village_bounds(arch, anchor);
        }
    }
    if tier == Tier::Dungeon {
        if let Some(arch) = DungeonArchetype::from_u16(archetype) {
            return dungeon_bounds(site_id, arch, anchor);
        }
    }
    let (hw, below_y, above_y) = match tier {
        Tier::Wonder => (10, 4, 18),
        Tier::Village => (32, 6, 14),
        Tier::Tower => (5, 3, 18),
        Tier::Dungeon => (7, 12, 6),
        Tier::Outpost => (6, 9, 16),
    };
    let (lo_y, hi_y) = ((anchor[1] - below_y).max(2), (anchor[1] + above_y).min(248));
    [
        [anchor[0] - hw, lo_y, anchor[2] - hw],
        [anchor[0] + hw, hi_y, anchor[2] + hw],
    ]
}
