//! 重力方块兜底与仙人掌支撑：生成的世界里没有悬空的沙和砂砾（含跨区块底面）。

mod common;
use common::{make, region};
use mw_world::{
    BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, LocalPos, Registry,
    Support, World, AIR,
};
use mw_worldgen::caves::CaveStage;
use mw_worldgen::climate::Biome;
use mw_worldgen::decor::Flora;
use mw_worldgen::Palette;

#[test]
fn no_falling_block_hangs_over_air() {
    let mut checked = 0;
    let mut boundary_checked = 0;
    for seed in [1, 2, 3] {
        let g = make(seed);
        let falling = [g.palette.sand, g.palette.red_sand, g.palette.gravel];
        for pos in region() {
            let c = g.generate(pos);
            let under_chunk =
                (pos.y > 0).then(|| g.generate(ChunkPos::new(pos.x, pos.y - 1, pos.z)));
            for (l, b) in c.iter() {
                if !falling.contains(&b) {
                    continue;
                }
                checked += 1;
                let below = if l.y == 0 {
                    let Some(uc) = under_chunk.as_ref() else {
                        continue;
                    };
                    boundary_checked += 1;
                    uc.get(LocalPos::new(l.x, 15, l.z))
                } else {
                    c.get(LocalPos::new(l.x, l.y - 1, l.z))
                };
                assert_ne!(below, AIR, "seed {seed} {pos:?} {l:?} 悬空");
            }
        }
    }
    assert!(checked > 300, "样本太少：{checked}");
    // 按高度和生态定向挑出地表赤砂/砂砾落在区块底面（y % 16 == 0）的区块，确保跨区块检查生效。
    'found: for seed in 1..=20 {
        let g = make(seed);
        let falling = [g.palette.sand, g.palette.red_sand, g.palette.gravel];
        for z in (-512..512).step_by(4) {
            for x in (-512..512).step_by(4) {
                if !matches!(
                    g.climate.biome(seed, x, z),
                    Biome::RedSand | Biome::GravelFlat
                ) {
                    continue;
                }
                let h = g.height.surface(seed, x, z);
                if h.rem_euclid(16) != 1 || h <= 16 {
                    continue;
                }
                let pos = ChunkPos::new(x.div_euclid(16), (h - 1).div_euclid(16), z.div_euclid(16));
                let c = g.generate(pos);
                let uc = g.generate(ChunkPos::new(pos.x, pos.y - 1, pos.z));
                for (l, b) in c.iter() {
                    if l.y == 0 && falling.contains(&b) {
                        boundary_checked += 1;
                        assert_ne!(
                            uc.get(LocalPos::new(l.x, 15, l.z)),
                            AIR,
                            "seed {seed} {pos:?} {l:?} 悬空"
                        );
                    }
                }
                if boundary_checked >= 8 {
                    break 'found;
                }
            }
        }
    }
    assert!(boundary_checked > 0, "未命中跨区块底面重力方块样本");
}

#[test]
fn red_sand_over_chunk_boundary_ravine_is_hardened() {
    let cave = CaveStage::default();
    let mut hits = 0;
    'search: for seed in 1..=20 {
        let g = make(seed);
        for z in (-512..512).step_by(2) {
            for x in (-512..512).step_by(2) {
                if g.climate.biome(seed, x, z) != Biome::RedSand {
                    continue;
                }
                let h = g.height.surface(seed, x, z);
                if h.rem_euclid(16) != 3 || h < 19 || !cave.is_cave(seed, x, h - 4, z) {
                    continue;
                }
                let cx = x.div_euclid(16);
                let cy = (h - 3).div_euclid(16);
                let cz = z.div_euclid(16);
                let (lx, lz) = (x.rem_euclid(16) as u8, z.rem_euclid(16) as u8);
                let upper = g.generate(ChunkPos::new(cx, cy, cz));
                let lower = g.generate(ChunkPos::new(cx, cy - 1, cz));
                let lower_rev = make(seed).generate(ChunkPos::new(cx, cy - 1, cz));
                let upper_rev = make(seed).generate(ChunkPos::new(cx, cy, cz));
                assert_eq!(lower.get(LocalPos::new(lx, 15, lz)), AIR);
                assert_eq!(
                    upper.get(LocalPos::new(lx, 0, lz)),
                    g.palette.decor.sandstone,
                    "seed {seed} ({x},{h},{z}) 底面赤砂未硬化"
                );
                assert_eq!(upper, upper_rev);
                assert_eq!(lower, lower_rev);
                hits += 1;
                if hits >= 3 {
                    break 'search;
                }
            }
        }
    }
    assert!(hits > 0, "未找到赤砂漠 h % 16 == 3 且下方为洞穴/裂谷的样本");
}

#[test]
fn cactus_requires_support_and_collapses_when_ground_removed() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let cactus = p.decor.cactus;
    let flower = p.decor.flora(Flora::CactusFlower);
    let def = reg.def(cactus).unwrap();
    assert!(def.solid && def.opaque && def.needs_support);

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let base = BlockPos::new(4, 4, 4);
    world.set_block(base, p.red_sand);
    world.set_block(base.offset([0, 1, 0]), cactus);
    world.set_block(base.offset([0, 2, 0]), cactus);
    world.set_block(base.offset([0, 3, 0]), flower);
    let mut sup = Support::new();
    sup.observe(&world.drain_events());
    assert!(
        sup.step(&mut world, &reg, 64).is_empty(),
        "有支撑时不应掉落"
    );

    world.set_block(base, AIR);
    sup.observe(&world.drain_events());
    let broke = sup.step(&mut world, &reg, 64);
    assert_eq!(broke.len(), 3);
    assert_eq!(broke[0].at, base.offset([0, 1, 0]));
    assert_eq!(broke[1].at, base.offset([0, 2, 0]));
    assert_eq!(broke[2].at, base.offset([0, 3, 0]));
    for dy in 1..=3 {
        assert_eq!(world.block(base.offset([0, dy, 0])), Some(AIR));
    }
}

#[test]
fn the_support_stage_runs_last() {
    let g = make(1);
    assert_eq!(g.stage_names().last(), Some(&"support"));
}
