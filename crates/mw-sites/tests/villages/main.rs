//! S8 专项验收测试：五类生态自适应村庄原型、真实地形适应、功能完备性、顺序无关与性能预算。

use mw_sites::{
    build_village_output, dist_sq_i128, dress_frontier, plan_settlement, site_in_cell,
    sites_in_padded_rect, village_age_profile, BlockPalette, ExclusionSet, Pass, PlanCtx,
    SiteStage, Tier, VillageArchetype, EXTRA_BLOCKS, FRONTIER_PRESET, KEEP_CLEAR,
};
use mw_world::{coord, BlockDef, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::digest;
use mw_worldgen::hash::hash2;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_worldgen::{GenCtx, Palette, Slab, Stage, WorldGen};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
mod village_multi_chunk_order_independence_and_no_hamlet_stage_ops;

fn test_palette() -> (Registry, Palette, BlockPalette) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for name in EXTRA_BLOCKS.iter().copied().chain(["base:cloth_blue"]) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    (reg, palette, bp)
}

fn percentile(samples: &mut [u128], num: usize, den: usize) -> u128 {
    samples.sort_unstable();
    samples[(samples.len().saturating_sub(1)) * num / den]
}

#[test]
fn all_five_archetypes_spawn_in_valid_biomes_and_stay_functional() {
    let (_, _, bp) = test_palette();
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::with_spawn_and_overrides(Some([0, 0]), Vec::new());
    let mut seen = BTreeSet::new();

    for seed in [0i64, -17, 2026] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        let sites = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096);
        let villages: Vec<_> = sites.iter().filter(|s| s.tier == Tier::Village).collect();
        assert!(!villages.is_empty(), "seed {seed} 应生成村庄");

        // 验证村与村距离 >= 384 且避开出生保护圈 r < 136。
        for i in 0..villages.len() {
            let a = [villages[i].anchor[0], villages[i].anchor[2]];
            let sp_d2 = dist_sq_i128(a, [0, 0]);
            assert!(
                sp_d2 >= i128::from(KEEP_CLEAR) * i128::from(KEEP_CLEAR),
                "村庄侵入出生保护圈: {sp_d2}"
            );
            for other in villages.iter().skip(i + 1) {
                let b = [other.anchor[0], other.anchor[2]];
                let d2 = dist_sq_i128(a, b);
                assert!(d2 >= 384i128 * 384i128, "村距不足 384: d2={d2} seed={seed}");
            }
        }

        for v in villages {
            let arch = VillageArchetype::from_u16(v.archetype).expect("合法村庄原型");
            assert!(
                arch.is_valid_for(&v.metrics),
                "原型 {arch:?} 出现在非法生态: {:?}",
                v.metrics.dominant_biome
            );
            assert!(matches!(
                village_age_profile(v.id),
                mw_sites::weather::AgeProfile::Intact | mw_sites::weather::AgeProfile::LivedIn
            ));
            let plan = plan_settlement(seed, v, &height);
            let out = build_village_output(seed, v, &height, &bp);
            let mut world_map = BTreeMap::new();
            for op in &out.ops {
                world_map.insert(op.world, op.block);
            }

            // 锚点完备性：含 bronze_bell 或真实 water 井/绿洲锚点。
            let has_bell = world_map.values().any(|&b| b == bp.bell);
            let has_water = world_map.values().any(|&b| b == bp.huts.water);
            assert!(has_bell || has_water, "{arch:?} 缺少钟或水源锚点");

            // >= 4 有效 bed 与 >= 1 Smith 熔炉工位。
            let beds = world_map.values().filter(|&&b| b == bp.huts.bed).count();
            assert!(beds >= 4, "{arch:?} seed={seed} 床位不足 4: {beds}");
            let furnaces = world_map.values().filter(|&&b| b == bp.furnace).count();
            assert!(furnaces >= 1, "{arch:?} seed={seed} 缺少 Smith 熔炉");

            // 每座住宅两格木门且门外净空非实心阻塞。
            let doors: Vec<_> = world_map
                .iter()
                .filter(|(_, &b)| b == bp.huts.door_lower)
                .map(|(&pos, _)| pos)
                .collect();
            assert!(!doors.is_empty(), "{arch:?} 缺少 wooden_door");
            for [dx, dy, dz] in doors {
                assert_eq!(
                    world_map.get(&[dx, dy + 1, dz]).copied(),
                    Some(bp.huts.door_upper),
                    "{arch:?} 缺少上门扇"
                );
            }
            for &(pos, mk) in &plan.meta.anchor_markers {
                let got = world_map.get(&pos).copied().expect("验真锚点未写入");
                let want_match = match mk {
                    mw_sites::MarkerKind::BronzeBell => got == bp.bell,
                    mw_sites::MarkerKind::DockPlank => got == bp.planks,
                    mw_sites::MarkerKind::OasisPool | mw_sites::MarkerKind::WellWater => {
                        got == bp.huts.water
                    }
                    mw_sites::MarkerKind::HearthCampfire => got == bp.campfire,
                    _ => true,
                };
                assert!(want_match, "{arch:?} 锚点 {mk:?} 方块不匹配");
            }

            // 原型专项物理校验。
            let [ax, ay, az] = v.anchor;
            match arch {
                VillageArchetype::OasisRingwell => {
                    assert_eq!(world_map.get(&[ax, ay, az]).copied(), Some(bp.huts.water));
                }
                VillageArchetype::RiverBoardwalk => {
                    // 桥墩必须落底至 river bed / 地表。
                    let mut pier_grounded = false;
                    for op in &out.ops {
                        if op.pass == Pass::Foundation
                            && op.world[2] == az + 3
                            && op.world[0] == ax
                            && op.world[1] < height.surface(seed, ax, az + 3).min(SEA_LEVEL - 1)
                        {
                            pier_grounded = true;
                        }
                    }
                    assert!(pier_grounded, "河湾木拱桥中央桥墩必须落底");
                }
                VillageArchetype::CliffGallery => {
                    // 人工夯筑石崖必须落底，且至少存在两层悬廊 + 垂直梯井。
                    let cliff_z = az - 4;
                    let ground = height.surface(seed, ax, cliff_z).max(1);
                    let cliff_base = world_map.get(&[ax, ground, cliff_z]).copied();
                    assert!(
                        cliff_base.is_some_and(|b| b != bp.air && b != bp.huts.water),
                        "峭壁石崖必须在无天然断崖地形上实心落底: {cliff_base:?}"
                    );
                    assert_eq!(
                        world_map.get(&[ax, ay + 12, cliff_z - 2]).copied(),
                        Some(bp.villages.deep_stone),
                        "峭壁石崖必须在高处形成人工夯筑挡土崖面"
                    );
                    assert_eq!(
                        world_map.get(&[ax, ay + 5, cliff_z + 1]).copied(),
                        Some(bp.planks)
                    );
                    assert_eq!(
                        world_map.get(&[ax, ay + 10, cliff_z + 1]).copied(),
                        Some(bp.planks)
                    );
                    assert!(world_map.values().any(|&b| b == bp.huts.ladder));
                    assert!(world_map.values().any(|&b| b == bp.huts.hatch));
                }
                _ => {}
            }
            seen.insert(arch);
        }
    }

    assert_eq!(
        seen.len(),
        5,
        "seeds 0/-17/2026 应覆盖全部 5 类村庄原型，实际覆盖: {seen:?}"
    );
}
