//! 地牢战利品纯表合法性、可选信号/洞穴注入差异及 Tier 2 命中区块性能预算测试。

use mw_sites::{
    build_dungeon_output, dungeon_chest_loot, sites_in_padded_rect, BlockPalette, DungeonArchetype,
    ExclusionSet, LateCavePalette, PlanCtx, SignalPalette, SiteStage, Tier, CHEST_AQUEDUCT_CISTERN,
    CHEST_AQUEDUCT_VAULT, CHEST_CATACOMB_CRYPT, CHEST_CATACOMB_VAULT, CHEST_CLASSIC_T1,
    CHEST_CLASSIC_T2, CHEST_CLASSIC_T3, CHEST_CLASSIC_T4, CHEST_FUNGAL_ALTAR, CHEST_FUNGAL_GALLERY,
    CHEST_GLACIAL_CORE, CHEST_GLACIAL_SIDE, CHEST_MINE_SHACK, CHEST_MINE_VAULT,
    CHEST_VOLCANIC_CORE, CHEST_VOLCANIC_PUMP, DUNGEON_EXTRA_BLOCKS, EXTRA_BLOCKS, OPTIONAL_BLOCKS,
    SITE_VERSION,
};
use mw_world::{coord, BlockDef, BlockRegistry, ChunkPos, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use mw_worldgen::{GenCtx, Palette, Slab, Stage, WorldGen};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

fn make_palette(with_optional: bool) -> (Registry, BlockPalette, WorldGen) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for &name in EXTRA_BLOCKS.iter().chain(DUNGEON_EXTRA_BLOCKS.iter()) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    if with_optional {
        for &name in OPTIONAL_BLOCKS {
            if reg.lookup(name).is_none() {
                reg.register(BlockDef::solid(name, 1)).unwrap();
            }
        }
    }
    let mut bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    if with_optional {
        if let Some(sig) = SignalPalette::from_lookup(|n| reg.lookup(n)) {
            bp = bp.with_signals(sig);
        }
        if let Some(late) = LateCavePalette::from_lookup(|n| reg.lookup(n)) {
            bp = bp.with_late_cave(late);
        }
    }
    let wg = WorldGen::standard(2026, palette);
    (reg, bp, wg)
}

#[test]
fn dungeon_loot_uses_only_base_sandbox_items_and_is_deterministic() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-sandbox/data/themes");
    let mut valid_keys = BTreeSet::new();
    for entry in std::fs::read_dir(dir).expect("read sandbox themes") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(path).unwrap();
        let mut rest = text.as_str();
        while let Some(idx) = rest.find("\"key\"") {
            rest = &rest[idx + 5..];
            let Some(after) = rest.trim_start().strip_prefix(':') else {
                continue;
            };
            let after = after.trim_start();
            if let Some(body) = after.strip_prefix('"') {
                if let Some(end) = body.find('"') {
                    valid_keys.insert(body[..end].to_owned());
                    rest = &body[end + 1..];
                }
            }
        }
    }
    assert!(valid_keys.len() >= 100);
    let tags = [
        (0u16, CHEST_MINE_SHACK),
        (0, CHEST_MINE_VAULT),
        (1, CHEST_AQUEDUCT_CISTERN),
        (1, CHEST_AQUEDUCT_VAULT),
        (2, CHEST_FUNGAL_GALLERY),
        (2, CHEST_FUNGAL_ALTAR),
        (3, CHEST_GLACIAL_SIDE),
        (3, CHEST_GLACIAL_CORE),
        (4, CHEST_VOLCANIC_PUMP),
        (4, CHEST_VOLCANIC_CORE),
        (5, CHEST_CATACOMB_CRYPT),
        (5, CHEST_CATACOMB_VAULT),
        (6, CHEST_CLASSIC_T1),
        (6, CHEST_CLASSIC_T2),
        (6, CHEST_CLASSIC_T3),
        (6, CHEST_CLASSIC_T4),
        (6, 0x2FF),
    ];
    for (arch, tag) in tags {
        let a = dungeon_chest_loot(2026, SITE_VERSION, 0xCAFE_BABE, arch, tag);
        let b = dungeon_chest_loot(2026, SITE_VERSION, 0xCAFE_BABE, arch, tag);
        assert_eq!(a, b);
        assert!(!a.is_empty());
        for entry in a {
            assert!(
                valid_keys.contains(entry.item),
                "arch={arch} tag=0x{tag:x} 非法底座物品键 {}",
                entry.item
            );
            assert!(entry.count > 0);
        }
    }
}

#[test]
fn optional_signal_and_late_cave_inject_cleanly() {
    let (_reg_base, bp_base, _) = make_palette(false);
    let (reg_ext, bp_ext, _) = make_palette(true);
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let sites = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096);
    if let Some(mine) = sites
        .iter()
        .find(|s| s.tier == Tier::Dungeon && s.archetype == DungeonArchetype::ShaftMine as u16)
    {
        let base_out =
            build_dungeon_output(2026, mine, DungeonArchetype::ShaftMine, &height, &bp_base);
        let ext_out =
            build_dungeon_output(2026, mine, DungeonArchetype::ShaftMine, &height, &bp_ext);
        let lever = reg_ext.lookup("base:lever").unwrap();
        assert!(base_out.ops.iter().all(|op| op.block != lever));
        assert!(ext_out.ops.iter().any(|op| op.block == lever));
    }
    if let Some(fungal) = sites.iter().find(|s| {
        s.tier == Tier::Dungeon && s.archetype == DungeonArchetype::FungalSanctuary as u16
    }) {
        let base_out = build_dungeon_output(
            2026,
            fungal,
            DungeonArchetype::FungalSanctuary,
            &height,
            &bp_base,
        );
        let ext_out = build_dungeon_output(
            2026,
            fungal,
            DungeonArchetype::FungalSanctuary,
            &height,
            &bp_ext,
        );
        let cave_moss = reg_ext.lookup("base:cave_moss").unwrap();
        assert!(base_out.ops.iter().all(|op| op.block != cave_moss));
        assert!(ext_out.ops.iter().any(|op| op.block == cave_moss));
    }
}

#[test]
fn tier2_hit_chunk_generation_meets_perf_budget() {
    let (_reg, bp, wg) = make_palette(false);
    let ex = ExclusionSet::empty();
    let stage = SiteStage::new(bp, ex.clone());
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let hit_chunks: Vec<ChunkPos> = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096)
        .into_iter()
        .filter(|s| s.tier == Tier::Dungeon)
        .take(32)
        .map(|s| {
            ChunkPos::new(
                coord(s.anchor[0].div_euclid(16) as i32),
                coord((s.anchor[1] - 12).div_euclid(16) as i32),
                coord(s.anchor[2].div_euclid(16) as i32),
            )
        })
        .collect();
    assert!(!hit_chunks.is_empty());
    let gctx = GenCtx {
        seed: 2026,
        palette: &wg.palette,
        height: &height,
        climate: &climate,
        deposits: &*wg.deposits,
    };
    let mut ns = Vec::with_capacity(hit_chunks.len());
    for &p in &hit_chunks {
        let mut warm = Slab::new(p, mw_world::AIR);
        stage.apply(&gctx, &mut warm);
        let mut s = Slab::new(p, mw_world::AIR);
        let t0 = Instant::now();
        stage.apply(&gctx, &mut s);
        ns.push(t0.elapsed().as_nanos());
    }
    ns.sort_unstable();
    let med_us = ns[ns.len() / 2] / 1000;
    let p99_us = ns[(ns.len() - 1) * 99 / 100] / 1000;
    eprintln!(
        "tier2 hit chunk perf: n={} med={med_us}us p99={p99_us}us",
        ns.len()
    );
    if cfg!(not(debug_assertions)) {
        assert!(med_us <= 400, "release 中位耗时超标: {med_us}us > 400us");
        assert!(p99_us <= 1500, "release p99 耗时超标: {p99_us}us > 1500us");
    }
}

#[test]
fn shaft_landings_and_mine_rooms_connected() {
    let (_reg, bp, _wg) = make_palette(false);
    let m = &bp.dungeons;
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let sites = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096);
    for arch in DungeonArchetype::ALL {
        let Some(site) = sites.iter().find(|s| {
            s.tier == Tier::Dungeon && DungeonArchetype::from_u16(s.archetype) == Some(arch)
        }) else {
            continue;
        };
        let out = build_dungeon_output(2026, site, arch, &height, &bp);
        let mut lmin = BTreeMap::<(i64, i64), i64>::new();
        let mut vox = BTreeMap::<[i64; 3], mw_world::BlockId>::new();
        for op in &out.ops {
            vox.insert(op.world, op.block);
            if op.block == m.ladder {
                lmin.entry((op.world[0], op.world[2]))
                    .and_modify(|y| *y = (*y).min(op.world[1]))
                    .or_insert(op.world[1]);
            }
        }
        let [ax, _, az] = site.anchor;
        if let Some(&y) = lmin.get(&(ax, az - 1)) {
            let under = vox.get(&[ax, y - 1, az]).copied().unwrap_or(bp.air);
            assert_ne!(under, m.lava, "{arch:?} 入口正下方不得为熔岩");
            if arch == DungeonArchetype::ShaftMine {
                assert_eq!(under, m.water, "废矿底坑应为安全水池");
            } else {
                assert!(
                    under != bp.air && under != m.water,
                    "{arch:?} 入口底端下方应为实心落脚板"
                );
            }
        }
        if arch == DungeonArchetype::GlacialFissure {
            let sy = lmin[&(ax, az - 23)];
            assert_eq!(vox.get(&[ax, sy - 1, az - 22]).copied(), Some(m.planks));
        }
    }
    let mut seen_tiers = BTreeSet::new();
    for seed in [0i64, -17, 2026] {
        let sctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        for site in sites_in_padded_rect(&sctx, -4096, -4096, 4096, 4096)
            .into_iter()
            .filter(|s| {
                s.tier == Tier::Dungeon && s.archetype == DungeonArchetype::ShaftMine as u16
            })
        {
            let p = mw_sites::DungeonParams::from_site_id(site.id, DungeonArchetype::ShaftMine);
            seen_tiers.insert(p.tiers);
            let [ax, _, az] = site.anchor;
            let surf = height.surface(seed, ax, az).clamp(24, 240);
            let tiers = i64::from(p.tiers.clamp(3, 4));
            let bottom_y = (surf - 6 - tiers * 8).max(6);
            let top_land = (surf - 8).max(bottom_y + 18);
            let lowest = (top_land - (tiers - 1) * 8).max(bottom_y + 2);
            let mid_y = (top_land - 8).max(lowest);
            let out = build_dungeon_output(seed, &site, DungeonArchetype::ShaftMine, &height, &bp);
            let vox: BTreeMap<_, _> = out.ops.iter().map(|o| (o.world, o.block)).collect();
            assert_eq!(vox.get(&[ax + 8, lowest, az - 3]).copied(), Some(bp.air));
            assert_eq!(vox.get(&[ax - 8, mid_y, az - 3]).copied(), Some(bp.air));
            assert_eq!(vox.get(&[ax - 2, mid_y, az - 5]).copied(), Some(bp.air));
        }
    }
    assert!(
        seen_tiers.contains(&3) && seen_tiers.contains(&4),
        "seen_tiers={seen_tiers:?}"
    );
}
