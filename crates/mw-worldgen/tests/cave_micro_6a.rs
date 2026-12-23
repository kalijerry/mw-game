//! 地下 `v2` 可选新方块、岩体谓词解耦、`6a` 微结构精修与全流程回退测试。

use std::sync::Arc;

use mw_world::{BlockRegistry, ChunkPos, HarvestReq, Registry, ToolKind, AIR};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_aquifer::AquiferPass;
use mw_worldgen::cave_basalt::BasaltLavaPass;
use mw_worldgen::cave_blocks_v2::{
    lookup_cave_blocks_v2, register_cave_blocks_v2, resolve_slot, CAVE_BLOCK_SPECS,
};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::cave_micro::{
    ambient_flags, sample_chunk_ambient, CaveMicroPass, AMBIENT_DRIP, AMBIENT_STEAM, AMBIENT_WIND,
};
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots};
use mw_worldgen::cave_tectonic::TectonicFungalPass;
use mw_worldgen::cave_thermal::DeepChamberPass;
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::decor::Flora;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{LateBlocks, Palette, GENERATOR_VERSION};

fn make_late_placeholder(p: &Palette) -> LateBlocks {
    LateBlocks {
        mud: p.dirt,
        hardpan: p.dirt,
        crag: p.stone,
        banded: p.stone,
        cattail: p.decor.flora(Flora::Cattail),
        kelp: p.decor.flora(Flora::Seagrass),
        leaf_pile: p.decor.flora(Flora::Fern),
        water_lily: p.decor.flora(Flora::BloomWhite),
        water_weed: p.decor.flora(Flora::Reed),
        stalagmite: p.stone,
        stalactite: p.stone,
        cave_moss: p.decor.moss_stone,
        glow_mushroom: p.decor.flora(Flora::ShroomPale),
        cave_crystal: p.decor.flora(Flora::GlowFern),
        boulder: p.stone,
        spire: p.stone,
        arch: p.stone,
    }
}

#[test]
fn optional_blocks_register_at_tail_with_spec_attributes() {
    assert_eq!(GENERATOR_VERSION, 1);
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let before_len = reg.len();

    assert_eq!(lookup_cave_blocks_v2(&reg), CaveBlocksV2::default());
    let late = make_late_placeholder(&p);
    assert_eq!(
        resolve_slot("crystal_cluster", &CaveBlocksV2::default(), &p, Some(&late)),
        Some(late.cave_crystal)
    );
    assert_eq!(
        resolve_slot("fungal_shelf", &CaveBlocksV2::default(), &p, Some(&late)),
        Some(late.glow_mushroom)
    );
    assert_eq!(
        resolve_slot("travertine", &CaveBlocksV2::default(), &p, None),
        Some(p.decor.limestone)
    );

    let v2 = register_cave_blocks_v2(&mut reg).unwrap();
    assert_eq!(reg.len(), before_len + CAVE_BLOCK_SPECS.len());
    assert_eq!(lookup_cave_blocks_v2(&reg), v2);

    let expect = [
        ("travertine", true, true, 1400, ToolKind::Pickaxe, 0, 0),
        ("basalt_column", true, true, 2000, ToolKind::Pickaxe, 1, 0),
        ("halite", true, true, 900, ToolKind::Pickaxe, 0, 0),
        ("geode_rind", true, true, 3500, ToolKind::Pickaxe, 2, 0),
        (
            "crystal_cluster",
            false,
            false,
            400,
            ToolKind::Pickaxe,
            0,
            7,
        ),
        ("fungal_shelf", false, false, 200, ToolKind::Axe, 0, 4),
        ("vent_sinter", true, true, 1800, ToolKind::Pickaxe, 1, 2),
        ("cave_root", true, true, 1200, ToolKind::Axe, 0, 0),
        ("red_shale", true, true, 1300, ToolKind::Pickaxe, 0, 0),
    ];
    for (i, (name, solid, opaque, break_ms, kind, min_tier, emission)) in
        expect.into_iter().enumerate()
    {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        assert_eq!(id.0 as usize, before_len + i, "{name} 须追加于末尾");
        let d = reg.def(id).unwrap();
        assert_eq!(d.solid, solid, "{name}");
        assert_eq!(d.opaque, opaque, "{name}");
        assert_eq!(d.break_ms, break_ms, "{name}");
        assert_eq!(d.harvest, Some(HarvestReq { kind, min_tier }), "{name}");
        assert_eq!(d.emission, emission, "{name}");
    }
}

#[test]
fn palette_rock_predicates_decouple_without_mutating_is_rock() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let v2 = register_cave_blocks_v2(&mut reg).unwrap();

    for base in [
        p.stone,
        p.decor.deep_stone,
        p.decor.limestone,
        p.decor.sandstone,
        p.decor.moss_stone,
    ] {
        assert!(p.is_rock(base));
        assert!(p.is_ore_host(base));
        assert!(p.is_carvable_rock(base, Some(&v2)));
        assert!(p.is_flora_host(base, Some(&v2)));
    }
    for id in [
        v2.travertine.unwrap(),
        v2.basalt_column.unwrap(),
        v2.halite.unwrap(),
        v2.red_shale.unwrap(),
    ] {
        assert!(!p.is_rock(id));
        assert!(!p.is_ore_host(id));
        assert!(p.is_carvable_rock(id, Some(&v2)));
        assert!(!p.is_carvable_rock(id, None));
    }
    for id in [
        v2.geode_rind.unwrap(),
        v2.crystal_cluster.unwrap(),
        v2.fungal_shelf.unwrap(),
        v2.vent_sinter.unwrap(),
        v2.cave_root.unwrap(),
    ] {
        assert!(!p.is_rock(id));
        assert!(!p.is_ore_host(id));
        assert!(!p.is_carvable_rock(id, Some(&v2)));
    }
    assert!(p.is_flora_host(v2.travertine.unwrap(), Some(&v2)));
    assert!(p.is_flora_host(v2.cave_root.unwrap(), Some(&v2)));
    assert!(p.is_flora_host(p.dirt, None));
    assert!(!p.is_flora_host(v2.geode_rind.unwrap(), Some(&v2)));
}

#[test]
fn micro_pass_places_features_and_ambient_flags_deterministically() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let gen = WorldGen::standard(99, p.clone());
    let ctx = gen.ctx();
    let zone = ZoneParams::sample(ctx.seed, 8, 8);

    let build_slab = || {
        let mut s = Slab::new(ChunkPos::new(0, 1, 0), p.stone);
        let mut m = CaveMask::empty();
        let (ox, oy, oz) = s.origin();
        for ly in 2..14 {
            for lz in 2..14 {
                for lx in 2..14 {
                    s.set(ox + lx as i64, oy + ly as i64, oz + lz as i64, AIR);
                    let kind = if lx < 8 {
                        CaveKind::A5FungalVault
                    } else {
                        CaveKind::A8Geode
                    };
                    m.set_kind(lx, ly, lz, kind);
                }
            }
        }
        (s, m)
    };
    let (mut slab, mut mask) = build_slab();
    let (mut slab2, mut mask2) = build_slab();
    let (ox, oy, oz) = slab.origin();
    CaveMicroPass::new().apply_pass(&ctx, zone, &CaveBlocksV2::default(), &mut mask, &mut slab);
    CaveMicroPass::new().apply_pass(&ctx, zone, &CaveBlocksV2::default(), &mut mask2, &mut slab2);

    let mut placed_any = false;
    for ly in 0..SIZE as usize {
        for lz in 0..SIZE as usize {
            for lx in 0..SIZE as usize {
                let (x, y, z) = (ox + lx as i64, oy + ly as i64, oz + lz as i64);
                let b1 = slab.get(x, y, z);
                assert_eq!(b1, slab2.get(x, y, z));
                if (2..14).contains(&lx)
                    && (2..14).contains(&ly)
                    && (2..14).contains(&lz)
                    && b1 != Some(AIR)
                {
                    placed_any = true;
                }
            }
        }
    }
    assert!(placed_any, "A5/A8 微结构在全 None 回退下应至少放置一格");

    let mut amb_mask = CaveMask::empty();
    for i in 0..SIZE as usize {
        amb_mask.set_kind(i, 1, 1, CaveKind::A2Travertine);
        amb_mask.set_kind(i, 2, 1, CaveKind::A9Geothermal);
        amb_mask.set_kind(i, 3, 1, CaveKind::A4FaultRift);
    }
    let a1 = sample_chunk_ambient(42, (0, 16, 0), &amb_mask);
    let a2 = sample_chunk_ambient(42, (0, 16, 0), &amb_mask);
    assert_eq!(a1, a2);
    assert_eq!(ambient_flags(42, 0, 0, 0, CaveKind::Solid, 0), 0);
    let mut seen = 0u8;
    for y in 0..48 {
        seen |= ambient_flags(
            7,
            y,
            20,
            y * 3,
            CaveKind::A2Travertine,
            CaveMask::FLAG_FLOODED,
        );
        seen |= ambient_flags(7, y, 20, y * 3, CaveKind::A9Geothermal, CaveMask::FLAG_LAVA);
        seen |= ambient_flags(7, y, 20, y * 3, CaveKind::A4FaultRift, 0);
    }
    assert_eq!(seen, AMBIENT_DRIP | AMBIENT_STEAM | AMBIENT_WIND);
}

#[test]
fn full_v2_pipeline_runs_with_all_none_cave_blocks() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let gen = WorldGen::standard(2025, p.clone());
    let ctx = gen.ctx();
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::new(NoPortals))
        .with_slot(
            CavePassSlot::Hall4b,
            Box::new(mw_worldgen::cave_karst::KarstPass::new()),
        )
        .with_slot(CavePassSlot::Hall4c, Box::new(TectonicFungalPass::new()))
        .with_slot(CavePassSlot::Deep5a, Box::new(BasaltLavaPass::new()))
        .with_slot(CavePassSlot::Deep5b, Box::new(AquiferPass::new()))
        .with_slot(CavePassSlot::Deep5c, Box::new(DeepChamberPass::new()))
        .with_slot(CavePassSlot::Decor6a, Box::new(CaveMicroPass::new()))
        .build();
    for cy in 0..3 {
        for cz in -1..=1 {
            for cx in -1..=1 {
                let mut slab = Slab::new(ChunkPos::new(cx, cy, cz), p.stone);
                let _ = pipe.run_passes(&ctx, &mut slab);
            }
        }
    }
}
