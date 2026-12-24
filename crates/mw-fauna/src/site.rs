//! 哪里刷：按种子从区块列里挑少数几列，列中心的生态决定是哪种动物。

use crate::species::{animals, Animal};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};

/// 平均每这么多个区块列有一群野生动物。
const HERD_ONE_IN: u64 = 40;
/// 比地表低这么多以内仍算地表（树下、坡脚）；再深就是洞里。
const SURFACE_SLACK: i64 = 3;

/// 这个区块列是否中签。`hash` 是宿主对 `(种子, 列)` 的确定性散列。
pub fn roll(hash: u64) -> bool {
    hash % HERD_ONE_IN == 1
}

/// 某一列方块所在的生态。
pub fn biome_at(seed: u64, x: i64, z: i64) -> Biome {
    LatticeClimate::default().biome(seed as i64, x, z)
}

/// 坐标在 `(x, z)` 这一列该出没哪种动物；同一生态有几种时按 `hash` 和各自权重挑一种。
pub fn herd_at(seed: u64, x: i64, z: i64, hash: u64) -> Option<&'static Animal> {
    let biome = biome_at(seed, x, z);
    let here = || animals().iter().filter(|a| a.habitats.contains(&biome));
    let total: u64 = here().map(|a| u64::from(a.weight)).sum();
    // 低位已经用来决定中不中签，挑种类用高位。
    let mut left = (hash >> 32) % total.max(1);
    here().find(|a| {
        let hit = left < u64::from(a.weight);
        left = left.saturating_sub(u64::from(a.weight));
        hit
    })
}

/// 高度 `y` 是否在地表附近，用来挡住洞穴里刷动物。
pub fn on_surface(seed: u64, x: i64, y: i64, z: i64) -> bool {
    y >= LayeredTerrain::default().surface(seed as i64, x, z) - SURFACE_SLACK
}

/// 能站野生动物的天然地表方块。
pub fn is_natural_ground(block: &str) -> bool {
    let name = block.strip_prefix("base:").unwrap_or(block);
    matches!(
        name,
        "grass" | "dirt" | "snow" | "red_sand" | "gravel" | "sand" | "topsoil_loam"
    ) || name.starts_with("biome_surface_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_has_an_animal() {
        for biome in Biome::ALL {
            assert!(
                animals().iter().any(|a| a.habitats.contains(&biome)),
                "{biome:?} 没有动物"
            );
        }
    }

    #[test]
    fn herds_follow_the_weights() {
        let here: Vec<_> = animals()
            .iter()
            .filter(|a| a.habitats.contains(&biome_at(7, 0, 0)))
            .collect();
        let total: u32 = here.iter().map(|a| a.weight).sum();
        let mut hits = std::collections::BTreeMap::new();
        for n in 0..u64::from(total) {
            let found = herd_at(7, 0, 0, n << 32).unwrap();
            *hits.entry(found.kind.as_str()).or_insert(0) += 1;
        }
        for a in here {
            assert_eq!(hits.get(a.kind.as_str()), Some(&a.weight), "{}", a.kind);
        }
    }

    #[test]
    fn caves_are_not_the_surface() {
        let top = LayeredTerrain::default().surface(7, 100, 100);
        assert!(on_surface(7, 100, top, 100));
        assert!(!on_surface(7, 100, top - 20, 100));
    }
}
