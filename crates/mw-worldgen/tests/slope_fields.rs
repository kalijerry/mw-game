//! 山海大陆三种实体地表及既有预设的编号、区块回归。

use mw_world::{Aabb, BlockPos, BlockRegistry, ChunkPos, Coord, Registry, AIR};
use mw_worldgen::landscape::{self, SurfaceMode};
use mw_worldgen::{digest, find_preset_spawn, Palette, WorldGen};

fn world(mode: SurfaceMode, soil: &str) -> (WorldGen, Registry) {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg)
        .unwrap()
        .with_loose_layers(&mut reg)
        .unwrap();
    let mut def = landscape::builtin();
    def.surface_mode = mode;
    for r in &mut def.recipes {
        r.vegetation = 0;
        if soil == "snow" {
            r.snow_line = 0;
        } else {
            r.surface = format!("base:{soil}");
        }
    }
    (WorldGen::mountains(42, p, &def).unwrap(), reg)
}

#[test]
fn all_seven_layers_have_walkable_and_replaceable_boxes() {
    let (wg, reg) = world(SurfaceMode::Smooth, "grass");
    for soil in ["grass", "dirt", "gravel", "snow"] {
        let base = reg.lookup(&format!("base:{soil}")).unwrap();
        assert!(!reg.def(base).unwrap().replace_on_place());
        for n in 1..=7 {
            let id = reg.lookup(&format!("base:loose_{soil}_{n}")).unwrap();
            let def = reg.def(id).unwrap();
            assert!(def.solid && !def.opaque && def.needs_support);
            assert!(def.replace_on_place());
            assert_eq!(def.textures, reg.def(base).unwrap().textures);
            assert_eq!(
                reg.collision_boxes(id),
                &[Aabb::new([0; 3], [32, 4 * n, 32])]
            );
        }
    }
    let spawn = find_preset_spawn(&wg).unwrap();
    for d in 0..2 {
        let p = BlockPos::new(spawn.x, spawn.y + d, spawn.z);
        assert_eq!(wg.chunk(p.chunk()).get(p.local()), AIR);
    }
}

#[test]
fn generated_layers_sit_on_dry_full_tiles_across_sections() {
    for soil in ["grass", "dirt", "snow", "gravel"] {
        let (wg, reg) = world(SurfaceMode::Smooth, soil);
        let base = reg.lookup(&format!("base:{soil}")).unwrap();
        let mut count = 0;
        // 雪线同时影响山体侵蚀，按各自的低地高度选择测试剖面。
        let [sx, sy, sz] = wg
            .height
            .mountains()
            .unwrap()
            .atlas()
            .spawn_candidate()
            .unwrap();
        let center = BlockPos::new(sx, sy, sz).chunk();
        for cx in center.x - 1..=center.x + 1 {
            for cy in center.y - 1..=center.y + 1 {
                let cp = ChunkPos::new(cx, cy, center.z);
                let chunk = wg.chunk(cp);
                for id in chunk.present() {
                    let def = reg.def(id).unwrap();
                    if !def.name.starts_with("base:loose_") {
                        continue;
                    }
                    assert!(def.name.starts_with(&format!("base:loose_{soil}_")));
                    for l in chunk.locations_of(id) {
                        let x = cp.origin().x + Coord::from(l.x);
                        let z = cp.origin().z + Coord::from(l.z);
                        let c = wg.height.land_column(x, z).unwrap();
                        assert_eq!(c.bed + 1, cp.origin().y + Coord::from(l.y));
                        assert_eq!(c.level, c.bed);
                        let under = BlockPos::new(x, c.bed, z);
                        let support = if cp == under.chunk() {
                            chunk.get(under.local())
                        } else {
                            wg.chunk(under.chunk()).get(under.local())
                        };
                        assert_eq!(support, base);
                        count += 1;
                    }
                }
            }
        }
        assert!(count > 0, "缓坡未铺设{soil}");
    }
}

#[test]
fn basic_keeps_only_rock_soil_and_water() {
    let (wg, _) = world(SurfaceMode::Basic, "grass");
    let p = &wg.palette;
    let allowed = [AIR, p.bedrock, p.stone, p.dirt, p.water];
    assert_eq!(wg.stages.len(), 1);
    for (x, z) in [(0, 0), (39, 43), (1188, 966), (-5689, -281)] {
        let c = wg.height.land_column(x, z).unwrap();
        assert_eq!(c.vegetation, 0);
        for y in [0, 24, c.bed, c.level, c.level + 1] {
            let pos = BlockPos::new(x, y, z);
            let chunk = wg.chunk(pos.chunk());
            assert!(chunk.present().all(|id| allowed.contains(&id)));
            if y == c.level {
                assert_eq!(chunk.get(pos.local()), c.cover);
            }
        }
    }
    assert!(find_preset_spawn(&wg).is_ok());
}

#[test]
fn appending_layers_keeps_classic_and_both_existing_generators_identical() {
    let mut reg = Registry::new();
    let a = Palette::register(&mut reg).unwrap();
    let b = a.clone().with_loose_layers(&mut reg).unwrap();
    let mut def = landscape::builtin();
    def.settlements = false;
    assert_eq!(def.surface_mode, SurfaceMode::Classic);
    let legacy = |p| WorldGen::mountains(42, p, &def).unwrap();
    let mut pairs = vec![(legacy(a.clone()), legacy(b.clone()))];
    for make in [
        WorldGen::standard,
        WorldGen::standard_v2_veins,
        WorldGen::flat,
        WorldGen::amplified,
    ] {
        pairs.push((make(42, a.clone()), make(42, b.clone())));
    }
    for (old, new) in pairs {
        assert!(!new.stage_names().contains(&"loose_layers"));
        for cp in [ChunkPos::new(0, 4, 0), ChunkPos::new(-1, 1, 2)] {
            assert_eq!(digest(&old.chunk(cp)), digest(&new.chunk(cp)));
        }
    }
}
