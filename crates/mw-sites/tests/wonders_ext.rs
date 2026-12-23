//! Tier 0 四座奇观生成不变量、不可开采契约、`SitePackExt` 测试桩与战利品表校验。

use mw_sites::{
    build_wonder_output, dist_sq_i128, sites_in_padded_rect, sites_in_rect, wonder_chest_loot,
    wonder_chest_loot_with_ext, ArchetypeDef, BlockPalette, ExclusionSet, LootEntry, LootPoolId,
    Piece, PlanCtx, RoomModuleDef, SitePackExt, SocketClass, Tag, Tier, WonderArchetype,
    CHEST_ARCH_CARGO, CHEST_ARCH_INN, CHEST_CITADEL_BARRACKS, CHEST_CITADEL_TREASURY,
    CHEST_OBELISK_RELIC, CHEST_RING_VAULT, CITADEL_MIN_RADIUS, EXTRA_BLOCKS, OBELISK_MIN_RADIUS,
    RING_MIN_RADIUS, SITE_VERSION, WONDER_EXTRA_BLOCKS, WONDER_VILLAGE_MIN_DIST,
};
use mw_world::{BlockDef, BlockRegistry, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::Palette;
use std::collections::{BTreeMap, BTreeSet};

fn make_palette() -> (Registry, BlockPalette) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for &name in EXTRA_BLOCKS.iter().chain(WONDER_EXTRA_BLOCKS.iter()) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    (reg, bp)
}

fn aabb_overlaps(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

#[test]
fn all_four_wonders_spawn_with_spacing_distance_and_reserved_invariants() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let reserved = vec![[1200, 1200, 1800, 1800], [-2200, -1400, -1600, -900]];
    let ex = ExclusionSet {
        spawn_xz: Some([0, 0]),
        keep_clear: 136,
        overrides: Vec::new(),
        reserved_rects: reserved.clone(),
    };
    let mut seen = BTreeSet::new();
    for seed in [2026i64, 42, -99, 7777] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        let sites = sites_in_padded_rect(&ctx, -8192, -8192, 8192, 8192);
        let wonders: Vec<_> = sites.iter().filter(|s| s.tier == Tier::Wonder).collect();
        let villages: Vec<_> = sites.iter().filter(|s| s.tier == Tier::Village).collect();
        assert!(!wonders.is_empty(), "seed {seed} 应生成奇观");

        for (i, w) in wonders.iter().enumerate() {
            let arch = WonderArchetype::from_u16(w.archetype).expect("合法奇观原型");
            seen.insert(arch);
            let center = [w.anchor[0], w.anchor[2]];
            let d2 = dist_sq_i128(center, [0, 0]);
            match arch {
                WonderArchetype::CavernCitadel => {
                    assert!(d2 >= i128::from(CITADEL_MIN_RADIUS) * i128::from(CITADEL_MIN_RADIUS));
                }
                WonderArchetype::ResonanceRing => {
                    assert!(d2 >= i128::from(RING_MIN_RADIUS) * i128::from(RING_MIN_RADIUS));
                }
                WonderArchetype::RiftObelisk => {
                    assert!(d2 >= i128::from(OBELISK_MIN_RADIUS) * i128::from(OBELISK_MIN_RADIUS));
                }
                WonderArchetype::WindcarvedArch => {
                    assert!(matches!(
                        w.metrics.dominant_biome,
                        Biome::RedSand | Biome::Scrub | Biome::GravelFlat
                    ));
                }
            }
            for &r in &reserved {
                assert!(
                    !aabb_overlaps(w.padded_xz, r),
                    "seed {seed} 奇观 {:?} 侵入 reserved_rects {:?}",
                    arch,
                    r
                );
            }
            // 奇观之间间距 >= 1024。
            for other in &wonders[i + 1..] {
                let od2 = dist_sq_i128(center, [other.anchor[0], other.anchor[2]]);
                assert!(
                    od2 >= 1024 * 1024,
                    "seed {seed} 奇观间距不足 1024: d2={od2}"
                );
            }
            // 奇观距村庄 >= 192。
            for v in &villages {
                let vd2 = dist_sq_i128(center, [v.anchor[0], v.anchor[2]]);
                let min_v = i128::from(WONDER_VILLAGE_MIN_DIST);
                assert!(
                    vd2 >= min_v * min_v,
                    "seed {seed} 奇观距村庄不足 {WONDER_VILLAGE_MIN_DIST}: d2={vd2}"
                );
            }
        }
    }
    assert_eq!(seen.len(), 4, "多组种子下应全部覆盖 4 座奇观原型: {seen:?}");
}

#[test]
fn unbreakable_fixtures_never_block_chest_access_and_silhouettes_bounded() {
    let (_reg, bp) = make_palette();
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let summaries = sites_in_rect(2026, &height, &climate, &ex, [-8192, -8192, 8192, 8192], 0);
    assert!(!summaries.is_empty());
    for sum in &summaries {
        assert!(
            (6..=12).contains(&sum.silhouette.len()),
            "奇观 {} 剪影盒数不在 6..=12: {}",
            sum.archetype,
            sum.silhouette.len()
        );
        let [bmin, bmax] = sum.bounds;
        for bx in &sum.silhouette {
            for axis in 0..3 {
                assert!(bx.min[axis] <= bx.max[axis]);
                assert!(bx.min[axis] >= bmin[axis] && bx.max[axis] <= bmax[axis]);
            }
        }
    }

    let sites = sites_in_padded_rect(&ctx, -8192, -8192, 8192, 8192);
    let mut checked = BTreeSet::new();
    for s in sites.iter().filter(|s| s.tier == Tier::Wonder) {
        let arch = WonderArchetype::from_u16(s.archetype).unwrap();
        if !checked.insert(arch) {
            continue;
        }
        let w = build_wonder_output(2026, s, arch, &height, &bp);
        assert!(!w.ops.is_empty());
        let mut world_map = BTreeMap::new();
        for op in &w.ops {
            for axis in 0..3 {
                assert!(
                    op.world[axis] >= s.bounds[0][axis] && op.world[axis] <= s.bounds[1][axis],
                    "{arch:?} 体素 {:?} 越出包围盒 {:?}",
                    op.world,
                    s.bounds
                );
            }
            world_map.insert(op.world, op.block);
        }
        // 所有宝箱与封存宝箱四周及顶面必须均为空气（不可被不可破坏件封堵）。
        for (&pos, &blk) in &world_map {
            if blk == bp.wonders.chest || blk == bp.wonders.sealed_chest {
                for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]] {
                    let nb = [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]];
                    assert_eq!(
                        world_map.get(&nb).copied(),
                        Some(bp.air),
                        "{arch:?} 宝箱 {pos:?} 相邻面 {nb:?} 非空气"
                    );
                }
            }
        }
        if arch == WonderArchetype::WindcarvedArch {
            let p = mw_sites::WonderParams::from_site_id(s.id, arch);
            let [ax, ay, az] = s.anchor;
            for u in [-11i64, 11] {
                for dy in [9i64, 16] {
                    let pt = if p.along_z {
                        [ax, ay + dy, az + u]
                    } else {
                        [ax + u, ay + dy, az]
                    };
                    assert_eq!(world_map.get(&pt).copied(), Some(bp.wonders.planks));
                }
            }
        }
        if arch == WonderArchetype::RiftObelisk {
            assert!(
                world_map.values().any(|&b| b == bp.wonders.realm_gate_core),
                "方尖碑应含 realm_gate_core"
            );
            assert!(
                world_map
                    .values()
                    .any(|&b| b == bp.wonders.realm_seal_stone),
                "方尖碑应含 realm_seal_stone"
            );
        }
    }
}

fn stub_loot(_seed: i64, _version: u32, _site_id: u64, _pool: LootPoolId) -> Vec<LootEntry> {
    vec![LootEntry {
        item: "quartz",
        count: 3,
    }]
}

#[test]
fn wonder_loot_keys_valid_and_site_pack_ext_stub_works() {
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
    let pools = [
        (0u16, CHEST_CITADEL_TREASURY),
        (0, CHEST_CITADEL_BARRACKS),
        (1, CHEST_ARCH_INN),
        (1, CHEST_ARCH_CARGO),
        (2, CHEST_RING_VAULT),
        (3, CHEST_OBELISK_RELIC),
        (3, 0x3FF),
    ];
    let empty_ext = SitePackExt::default();
    assert!(empty_ext.is_empty());
    for (arch, tag) in pools {
        let a = wonder_chest_loot(2026, SITE_VERSION, 0x1234_5678, arch, tag);
        let b = wonder_chest_loot_with_ext(2026, SITE_VERSION, 0x1234_5678, arch, tag, &empty_ext);
        assert_eq!(a, b);
        assert!(!a.is_empty());
        for e in a {
            assert!(
                valid_keys.contains(e.item),
                "arch={arch} tag=0x{tag:x} 非法底座物品键 {}",
                e.item
            );
            assert!(e.count > 0);
        }
    }

    // 测试桩注入额外原型、房间变体与掉落回调（零外部玩法包依赖）。
    const STUB_BIOMES: &[Biome] = &[Biome::Meadow];
    const STUB_TAGS: &[Tag] = &[Tag::InscriptionAltar];
    const STUB_PIECES: &[Piece] = &[];
    let ext = SitePackExt {
        extra_archetypes: vec![ArchetypeDef {
            id: "stub_meadow_shrine",
            tier: Tier::Wonder,
            weight: 100,
            min_radius: 256,
            allowed_biomes: STUB_BIOMES,
        }],
        extra_modules: vec![RoomModuleDef {
            id: "stub_altar_room",
            socket: SocketClass::Arch,
            min: [-3, 0, -3],
            max: [3, 5, 3],
            ports: &[],
            pieces: STUB_PIECES,
            tags: STUB_TAGS,
        }],
        extra_loot: vec![(CHEST_RING_VAULT, stub_loot)],
    };
    assert!(!ext.is_empty());
    assert_eq!(
        ext.matching_archetypes(Tier::Wonder, [400, 0], Biome::Meadow)
            .len(),
        1
    );
    assert!(ext
        .matching_archetypes(Tier::Wonder, [100, 0], Biome::Meadow)
        .is_empty());
    assert_eq!(ext.modules_for(SocketClass::Arch).len(), 1);
    let base_len = wonder_chest_loot(2026, SITE_VERSION, 99, 2, CHEST_RING_VAULT).len();
    let ext_loot = wonder_chest_loot_with_ext(2026, SITE_VERSION, 99, 2, CHEST_RING_VAULT, &ext);
    assert_eq!(ext_loot.len(), base_len + 1);
    assert_eq!(ext_loot.last().unwrap().item, "quartz");
}
