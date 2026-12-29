//! `frontier` 的测试：核对高塔与奇观剪影转换及非前沿预设惰性初始化。

use super::*;
use mw_world::BlockDef;
use mw_worldgen::Palette;

fn test_registry() -> Registry {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for name in mw_sites::EXTRA_BLOCKS
        .iter()
        .copied()
        .chain(mw_sites::TOWER_EXTRA_BLOCKS.iter().copied())
        .chain(mw_sites::WONDER_EXTRA_BLOCKS.iter().copied())
    {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    reg
}

#[test]
fn converts_tower_silhouettes_to_bounded_cells() {
    let reg = test_registry();
    let terrain = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let sites = sites_in_rect(2026, &terrain, &climate, &ex, [-1600, -1600, 1600, 1600], 2);
    let towers: Vec<_> = sites.into_iter().filter(|s| s.tier == 2).collect();
    assert!(!towers.is_empty(), "应能查询到至少一座 Tier 1B 高塔");
    for t in towers.iter().take(5) {
        let cells = silhouette_to_cells(&t.silhouette, &reg);
        assert!(!cells.is_empty(), "高塔剪影转换为 Cells 后不应为空");
        let [bmin, bmax] = t.bounds;
        for (p, id) in cells {
            assert!(p.x >= bmin[0] && p.x <= bmax[0]);
            assert!(p.y >= bmin[1] && p.y <= bmax[1]);
            assert!(p.z >= bmin[2] && p.z <= bmax[2]);
            assert_ne!(id, mw_world::AIR);
        }
    }
}

#[test]
fn non_frontier_preset_does_not_initialize_landmarks() {
    let mut fl = FrontierLandmarks::default();
    fl.refresh(2026, [0, 0], 256);
    assert!(fl.landmarks.is_none());
    assert_eq!(fl.reach(DVec3::ZERO, 512.0), 0.0);
    assert_eq!(site_label(2, 0), "frontier_tower_cantilever_beacon");
    assert_eq!(site_label(2, 4), "frontier_tower_chain_skywatch");
    assert_eq!(site_label(0, 0), "frontier_wonder_cavern_citadel");
    assert_eq!(site_label(0, 1), "frontier_wonder_windcarved_arch");
    assert_eq!(site_label(0, 2), "frontier_wonder_resonance_ring");
    assert_eq!(site_label(0, 3), "frontier_wonder_rift_obelisk");
    assert_eq!(site_label(0, 9), "frontier_wonder");
}

#[test]
fn converts_wonder_silhouettes_to_bounded_cells() {
    let reg = test_registry();
    let terrain = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let sites = sites_in_rect(2026, &terrain, &climate, &ex, [-5000, -5000, 5000, 5000], 0);
    assert!(!sites.is_empty(), "应能查询到至少一座 Tier 0 奇观");
    for w in sites.iter().take(4) {
        assert!((6..=12).contains(&w.silhouette.len()));
        let cells = silhouette_to_cells(&w.silhouette, &reg);
        assert!(!cells.is_empty(), "奇观剪影转换为 Cells 后不应为空");
        let [bmin, bmax] = w.bounds;
        for (p, id) in cells {
            assert!(p.x >= bmin[0] && p.x <= bmax[0]);
            assert!(p.y >= bmin[1] && p.y <= bmax[1]);
            assert!(p.z >= bmin[2] && p.z <= bmax[2]);
            assert_ne!(id, mw_world::AIR);
        }
    }
}
