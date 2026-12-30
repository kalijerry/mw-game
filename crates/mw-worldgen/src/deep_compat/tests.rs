//! 深层兼容续生成地形预设 `deep_continuation` 的确定性与宏观尺度验证。

use super::*;
use crate::access::{digest, SIZE};
use crate::find_preset_spawn;
use mw_world::{BlockPos, ChunkPos, Coord, LocalPos, Registry, AIR};

fn make_gen(seed: i64) -> (Palette, WorldGen) {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    let wg = WorldGen::deep_continuation(seed, pal.clone());
    (pal, wg)
}

fn block_at(wg: &WorldGen, x: Coord, y: Coord, z: Coord) -> mw_world::BlockId {
    let pos = BlockPos::new(x, y, z);
    wg.chunk(pos.chunk()).get(pos.local())
}

#[test]
fn deterministic_and_seed_sensitive() {
    let (_, a) = make_gen(2026);
    let (_, b) = make_gen(2026);
    let (_, c) = make_gen(2027);
    let pos = ChunkPos::new(3, 4, -5);
    assert_eq!(digest(&a.chunk(pos)), digest(&b.chunk(pos)));
    assert_ne!(digest(&a.chunk(pos)), digest(&c.chunk(pos)));
    assert_eq!(
        a.stage_names(),
        vec!["deep_compat_terrain", "deep_compat_underground"]
    );
}

#[test]
fn vertical_bounds_are_air_outside_range() {
    let (_, wg) = make_gen(42);
    let below = wg.chunk(ChunkPos::new(0, -5, 0)); // y = -80..-65
    assert!(below.iter().all(|(_, id)| id == AIR));

    let above = wg.chunk(ChunkPos::new(0, 20, 0)); // y = 320..335
    assert!(above.iter().all(|(_, id)| id == AIR));

    // y = -64 处必须是基岩，证明下界精确对齐 MIN_Y。
    assert_eq!(MIN_Y, -64);
    assert_eq!(MAX_Y, 319);
    assert_eq!(SEA_LEVEL, 62);
}

#[test]
fn bedrock_floor_and_taper() {
    let (pal, wg) = make_gen(77);
    let mut counts = [0usize; 6]; // y = -64..-59
    for cz in -2..2 as Coord {
        for cx in -2..2 as Coord {
            let chunk = wg.chunk(ChunkPos::new(cx, -4, cz)); // y = -64..-49
            for lz in 0..SIZE as u8 {
                for lx in 0..SIZE as u8 {
                    for i in 0..6u8 {
                        let b = chunk.get(LocalPos::new(lx, i, lz));
                        if b == pal.bedrock {
                            counts[i as usize] += 1;
                        }
                    }
                }
            }
        }
    }
    let total = (4 * 4 * SIZE * SIZE) as usize;
    assert_eq!(counts[0], total, "Y=-64 必须全部为基岩");
    assert!(counts[1] > counts[2], "Y=-63 基岩应多于 Y=-62: {counts:?}");
    assert!(counts[2] > counts[3], "Y=-62 基岩应多于 Y=-61: {counts:?}");
    assert!(counts[3] > counts[4], "Y=-61 基岩应多于 Y=-60: {counts:?}");
    assert!(counts[4] > 0, "Y=-60 仍应有少量基岩: {counts:?}");
    assert_eq!(counts[5], 0, "Y=-59 不得出现基岩");
}

#[test]
fn rock_smoothly_transitions_to_deep_stone_around_zero() {
    let (pal, wg) = make_gen(1234);
    let mut deep_counts = [0usize; 10]; // y = -1..=8
    let mut stone_counts = [0usize; 10];
    for cz in -3..3 as Coord {
        for cx in -3..3 as Coord {
            let below = wg.chunk(ChunkPos::new(cx, -1, cz)); // y = -16..-1
            let above = wg.chunk(ChunkPos::new(cx, 0, cz)); // y = 0..15
            for lz in (0..SIZE as u8).step_by(2) {
                for lx in (0..SIZE as u8).step_by(2) {
                    let b_neg = below.get(LocalPos::new(lx, 15, lz));
                    if b_neg == pal.decor.deep_stone {
                        deep_counts[0] += 1;
                    } else if b_neg == pal.stone {
                        stone_counts[0] += 1;
                    }
                    for ly in 0..9u8 {
                        let b = above.get(LocalPos::new(lx, ly, lz));
                        let idx = (ly + 1) as usize;
                        if b == pal.decor.deep_stone {
                            deep_counts[idx] += 1;
                        } else if b == pal.stone {
                            stone_counts[idx] += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(stone_counts[0], 0, "Y=-1 不得出现普通岩石");
    assert!(deep_counts[0] > 0, "Y=-1 应存在深层岩");
    assert_eq!(deep_counts[9], 0, "Y=8 不得出现深层岩");
    assert!(stone_counts[9] > 0, "Y=8 应存在普通岩石");
    // Y=0..=7 之间深层岩占比整体单调下降。
    let ratio = |i: usize| deep_counts[i] * 1000 / (deep_counts[i] + stone_counts[i]).max(1);
    assert!(
        ratio(1) > ratio(4) && ratio(4) > ratio(8),
        "Y=0..=7 过渡应单调递减: r0={} r3={} r7={}",
        ratio(1),
        ratio(4),
        ratio(8)
    );
    assert!(
        deep_counts[1] > 0 && stone_counts[1] > 0,
        "Y=0 应混合两种岩层"
    );
    assert!(
        deep_counts[8] > 0 && stone_counts[8] > 0,
        "Y=7 应混合两种岩层"
    );
}

#[test]
fn sea_level_and_land_range_present() {
    let (pal, wg) = make_gen(2026);
    let mut saw_ocean = false;
    let mut saw_land = false;
    let mut min_h = MAX_Y;
    let mut max_h = MIN_Y;
    for z in (-1024..=1024 as Coord).step_by(32) {
        for x in (-1024..=1024 as Coord).step_by(32) {
            let h = wg.height.surface(wg.seed, x, z);
            min_h = min_h.min(h);
            max_h = max_h.max(h);
            assert!(
                (MIN_Y + 12..=MAX_Y - 12).contains(&h),
                "高度越界 ({x},{z}) => {h}"
            );
            if h < SEA_LEVEL && !saw_ocean {
                assert_eq!(block_at(&wg, x, SEA_LEVEL, z), pal.water);
                assert_eq!(block_at(&wg, x, SEA_LEVEL + 1, z), AIR);
                saw_ocean = true;
            }
            if h > SEA_LEVEL + 4 && !saw_land {
                assert_eq!(block_at(&wg, x, h + 1, z), AIR);
                assert_ne!(block_at(&wg, x, h, z), AIR);
                saw_land = true;
            }
        }
    }
    assert!(
        saw_ocean,
        "样本范围应包含海平面以下海域 (min={min_h}, max={max_h})"
    );
    assert!(
        saw_land,
        "样本范围应包含海平面以上陆地 (min={min_h}, max={max_h})"
    );
    assert!(
        max_h >= 110,
        "样本范围应包含起伏高地 (min={min_h}, max={max_h})"
    );
}

#[test]
fn underground_carves_caves_and_places_ores() {
    let (pal, wg) = make_gen(99);
    let mut caves = 0usize;
    let mut ores = 0usize;
    let mut lava = 0usize;
    for cy in [-4, -3, -2, -1, 0, 1] as [Coord; 6] {
        for cz in 0..3 as Coord {
            for cx in 0..3 as Coord {
                let chunk = wg.chunk(ChunkPos::new(cx, cy, cz));
                for (_, id) in chunk.iter() {
                    if id == pal.air {
                        caves += 1;
                    } else if id == pal.lava.source {
                        lava += 1;
                    } else if pal.ore.contains(&id) {
                        ores += 1;
                    }
                }
            }
        }
    }
    assert!(caves > 50, "地下应生成洞穴空间，实际 {caves}");
    assert!(ores > 20, "地下应散布矿物，实际 {ores}");
    assert!(lava > 0, "深层溶洞应生成熔岩，实际 {lava}");
}

#[test]
fn extreme_and_negative_coords_stay_safe() {
    let (pal, wg) = make_gen(5);
    let far_x: Coord = 10_000_000_000;
    let far_z: Coord = -10_000_000_000;
    let h = wg.height.surface(wg.seed, far_x, far_z);
    assert!((MIN_Y + 12..=MAX_Y - 12).contains(&h));
    assert_eq!(block_at(&wg, far_x, MIN_Y, far_z), pal.bedrock);

    // 跨区块边界的相邻列高度应平滑衔接。
    let left = wg.height.surface(wg.seed, -1, 16);
    let right = wg.height.surface(wg.seed, 0, 16);
    assert!(
        (left - right).abs() <= 4,
        "跨边界跳变过大: {left} vs {right}"
    );
}

#[test]
fn preset_spawn_succeeds_across_seeds() {
    for seed in [0, 1, 42, 2026] {
        let (pal, wg) = make_gen(seed);
        let spawn = find_preset_spawn(&wg).unwrap();
        let floor = block_at(&wg, spawn.x, spawn.y - 1, spawn.z);
        assert_ne!(floor, AIR);
        assert_ne!(floor, pal.water);
        assert_eq!(block_at(&wg, spawn.x, spawn.y, spawn.z), AIR);
        assert_eq!(block_at(&wg, spawn.x, spawn.y + 1, spawn.z), AIR);
    }
}
