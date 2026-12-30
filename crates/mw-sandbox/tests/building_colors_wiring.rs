//! 16 色建筑染色家族、铜氧化打蜡与混凝土固化的跨模块集成测试。
//!
//! 覆盖 `building_colors`、`building_ext`、`building_material_rules`、
//! `building_palette`、`concrete` 与物品/方块注册表之间的串联契约。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::Catalog;
use mw_sandbox::building_colors::{
    all_block_names, extra_banner_info, is_tinted_glass, EXTRA_BANNERS, EXTRA_COLORS, TINTED_GLASS,
};
use mw_sandbox::building_ext::register_building_extensions;
use mw_sandbox::building_material_rules::*;
use mw_sandbox::building_palette::*;
use mw_sandbox::{concrete, construction};
use mw_world::{BlockDef, BlockId, BlockRegistry, Coord, HarvestReq, Registry, Shape, ToolKind};

fn base_registry() -> Registry {
    use mw_sandbox as s;
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    s::blocks::register_basic_blocks(&mut r).unwrap();
    s::doors::register_door_blocks(&mut r).unwrap();
    s::bed::register_bed_block(&mut r).unwrap();
    s::charge::register_charge_blocks(&mut r).unwrap();
    s::hopper::register_hopper_blocks(&mut r).unwrap();
    s::crafter::register_crafter_block(&mut r).unwrap();
    construction::register_construction_blocks(&mut r).unwrap();
    s::rail::register_rail_blocks(&mut r).unwrap();
    s::campfire::register_campfire_blocks(&mut r).unwrap();
    s::casting_bed::register_casting_blocks(&mut r).unwrap();
    s::enchant::register_enchant_blocks(&mut r).unwrap();
    s::mainline_blocks::register_mainline_blocks(&mut r).unwrap();
    s::utility_blocks::register_utility_blocks(&mut r).unwrap();
    s::omni::register_omni_block(&mut r).unwrap();
    s::emitter::register_emitter_blocks(&mut r).unwrap();
    s::cartography::register_cartography_blocks(&mut r).unwrap();
    s::brewing::register_brewing_blocks(&mut r).unwrap();
    s::farming_blocks::register_farming_blocks(&mut r).unwrap();
    s::camping::register_camping_tail(&mut r).unwrap();
    s::jukebox::register_jukebox_block(&mut r).unwrap();
    s::storage_blocks::register_storage_blocks(&mut r).unwrap();
    s::copper_golem::register_copper_golem_blocks(&mut r).unwrap();
    r
}

fn snapshot(reg: &Registry) -> Vec<(BlockId, String)> {
    (0..reg.len())
        .map(|i| {
            let id = BlockId(i as u32);
            (id, reg.def(id).expect("连续方块编号").name.clone())
        })
        .collect()
}

fn rgb_bytes(color: DyeColor) -> [u8; 3] {
    let v = color.rgb();
    [
        ((v >> 16) & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    ]
}

#[test]
fn building_colors_and_concrete_register_together_without_conflicts() {
    let mut reg = base_registry();
    let before = snapshot(&reg);
    let ext_first = register_building_extensions(&mut reg).unwrap();
    concrete::register_blocks(&mut reg).unwrap();
    let after_first = snapshot(&reg);
    let ext_second = register_building_extensions(&mut reg).unwrap();
    concrete::register_blocks(&mut reg).unwrap();

    assert_eq!(ext_first.len(), 57);
    assert!(ext_second.is_empty());
    assert_eq!(after_first, snapshot(&reg));
    assert_eq!(&after_first[..before.len()], before.as_slice());
    assert_eq!(after_first.len(), before.len() + 57 + 32);

    let mut ids = BTreeSet::new();
    for name in all_block_names() {
        let id = reg.lookup(&name).expect("扩展方块已登记");
        assert!(id.0 as usize >= before.len() && ids.insert(id));
    }
    let req = HarvestReq {
        kind: ToolKind::Pickaxe,
        min_tier: 0,
    };
    for color in DyeColor::ALL {
        let powder_id = reg.lookup(&color.concrete_powder_block()).unwrap();
        let solid_id = reg.lookup(&color.concrete_block()).unwrap();
        assert!(powder_id.0 as usize >= before.len() && solid_id.0 as usize >= before.len());
        assert!(ids.insert(powder_id) && ids.insert(solid_id));
        let p = reg.def(powder_id).unwrap();
        let s = reg.def(solid_id).unwrap();
        assert!(p.falling && p.solid && p.opaque);
        assert!(!s.falling && s.solid && s.opaque && s.harvest == Some(req));
    }

    let tinted = reg.def(reg.lookup(TINTED_GLASS).unwrap()).unwrap();
    assert!(tinted.solid && tinted.opaque && is_tinted_glass(TINTED_GLASS));
    assert!(!is_tinted_glass("base:glass_cyan"));
    let carpet = reg.def(reg.lookup("base:carpet_lime").unwrap()).unwrap();
    assert!(!carpet.solid && !carpet.opaque && matches!(carpet.shape, Shape::Boxes(_)));
}

#[test]
fn sixteen_color_palette_and_items_wire_deterministically() {
    let mut merged = BTreeSet::new();
    for c in construction::COLORS {
        assert!(merged.insert(if c == "purple" { "violet" } else { c }));
    }
    for c in EXTRA_COLORS {
        assert!(merged.insert(c));
    }
    let palette: BTreeSet<&str> = DyeColor::ALL.into_iter().map(DyeColor::slug).collect();
    assert_eq!(merged, palette);

    assert_eq!(EXTRA_BANNERS.len(), EXTRA_COLORS.len());
    for (slug, (name, _, _)) in EXTRA_COLORS.iter().zip(EXTRA_BANNERS.iter()) {
        let color = DyeColor::from_slug(slug).unwrap();
        let (rgb, label) = extra_banner_info(name).unwrap();
        assert_eq!(rgb, rgb_bytes(color));
        assert!(!label.is_empty());
    }
    assert_eq!(extra_banner_info("base:banner_unknown"), None);

    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    let pos = catalog
        .item_keys()
        .position(|k| k == "concrete_powder_white")
        .unwrap();
    concrete::append_items(&mut catalog).unwrap();
    assert_eq!(
        catalog
            .item_keys()
            .position(|k| k == "concrete_powder_white"),
        Some(pos)
    );
    let (items, recipes) = catalog.build().unwrap();
    for color in DyeColor::ALL {
        let dye_id = items.id(color.dye_key()).unwrap();
        let powder_id = items
            .id(&format!("concrete_powder_{}", color.slug()))
            .unwrap();
        assert!(items.id(&format!("concrete_{}", color.slug())).is_some());
        let makers = recipes.makers(powder_id);
        assert!(makers
            .iter()
            .any(|r| r.ingredients().iter().any(|s| s.item == dye_id)));
    }
}

#[test]
fn concrete_curing_and_sponge_absorption_are_deterministic_at_large_coord() {
    let mut reg = base_registry();
    register_building_extensions(&mut reg).unwrap();
    concrete::register_blocks(&mut reg).unwrap();

    let o: [Coord; 3] = [1_000_000_000_000, 64, -1_000_000_000_000];
    let far_x = o[0] + SPONGE_ABSORB_RADIUS + 2;
    let water: BTreeSet<[Coord; 3]> = [
        [o[0] + 1, o[1], o[2]],
        [o[0] + 2, o[1], o[2]],
        [far_x, o[1], o[2]],
    ]
    .into_iter()
    .collect();
    let powders = [
        ([o[0] + 2, o[1], o[2] + 1], DyeColor::Cyan),
        ([far_x, o[1], o[2] + 1], DyeColor::Magenta),
        ([o[0] - 20, o[1], o[2]], DyeColor::Lime),
    ];

    let run = || -> BTreeMap<[Coord; 3], BlockId> {
        let drained = sponge_absorb_cells(o, |p| water.contains(&p));
        assert!(drained.len() <= SPONGE_ABSORB_LIMIT);
        let wet: BTreeSet<[Coord; 3]> = water
            .iter()
            .copied()
            .filter(|p| !drained.contains(p))
            .collect();
        powders
            .into_iter()
            .map(|([x, y, z], c)| {
                let adj = [
                    [1, 0, 0],
                    [-1, 0, 0],
                    [0, 1, 0],
                    [0, -1, 0],
                    [0, 0, 1],
                    [0, 0, -1],
                ]
                .into_iter()
                .any(|[dx, dy, dz]| wet.contains(&[x + dx, y + dy, z + dz]));
                let raw = c.concrete_powder_block();
                let res = harden_concrete_powder(&raw, adj).unwrap_or(raw);
                ([x, y, z], reg.lookup(&res).unwrap())
            })
            .collect()
    };

    let first = run();
    assert_eq!(first, run());
    let expected = [
        DyeColor::Cyan.concrete_powder_block(),
        DyeColor::Magenta.concrete_block(),
        DyeColor::Lime.concrete_powder_block(),
    ];
    for ((pos, _), exp) in powders.iter().zip(expected.iter()) {
        assert_eq!(first[pos], reg.lookup(exp).unwrap());
    }
}

#[test]
fn copper_oxidation_waxing_and_dyed_families_never_cross_match() {
    for family in CopperFamily::ALL {
        let state = CopperState {
            stage: OxidationStage::Clean,
            waxed: false,
        };
        let clean = state.block_name(family);
        assert_eq!(advance_copper_block(&clean, 10, 10), None);
        let exposed = advance_copper_block(&clean, 9, 10).unwrap();
        let waxed = wax_copper_block(&exposed).unwrap();
        assert_eq!(advance_copper_block(&waxed, 0, u32::MAX), None);
        assert_eq!(wax_copper_block(&waxed), None);
        assert_eq!(scrape_copper_block(&waxed), Some(exposed.clone()));
        assert_eq!(scrape_copper_block(&exposed), Some(clean.clone()));
        assert_eq!(scrape_copper_block(&clean), None);
        assert_eq!(parse_dyed_block(&clean), None);
        assert_eq!(redye_block(&waxed, DyeColor::Blue), None);
        assert_eq!(bleach_to_white(&exposed), None);
        assert_eq!(harden_concrete_powder(&clean, true), None);
    }
    for family in DyedBlockFamily::ALL {
        for color in DyeColor::ALL {
            let name = family.block_name(color);
            assert_eq!(parse_dyed_block(&name), Some((family, color)));
            assert_eq!(parse_copper_block(&name), None);
            assert_eq!(advance_copper_block(&name, 0, u32::MAX), None);
            assert_eq!(wax_copper_block(&name), None);
            assert_eq!(scrape_copper_block(&name), None);
        }
    }
    for bad in [
        TINTED_GLASS,
        "base:banner_pink",
        "base:waxed_waxed_copper_block",
        "copper_block",
        "base:concrete_powder_cyan ",
        "base:wool_not_a_color",
    ] {
        assert_eq!(parse_copper_block(bad), None);
        assert_eq!(parse_dyed_block(bad), None);
        assert_eq!(harden_concrete_powder(bad, true), None);
    }
}

#[test]
fn glazed_state_packing_and_dye_mixing_stay_closed_and_bijective() {
    use GlazedFacing as F;
    let mut seen = BTreeSet::new();
    for color in DyeColor::ALL {
        for facing in [F::North, F::East, F::South, F::West] {
            let packed = pack_glazed_state(color, facing);
            assert!(packed < 64 && seen.insert(packed));
            assert_eq!(unpack_glazed_state(packed), Some((color, facing)));
            assert_eq!(
                facing.rotate_cw().rotate_cw().rotate_cw().rotate_cw(),
                facing
            );
        }
    }
    assert_eq!(seen.len(), 64);
    assert!((64u8..=u8::MAX).all(|v| unpack_glazed_state(v).is_none()));
    for a in DyeColor::ALL {
        for b in DyeColor::ALL {
            let ab = mix_dyes(a, b);
            assert_eq!(ab, mix_dyes(b, a));
            if let Some(out) = ab {
                let powder = out.concrete_powder_block();
                assert_eq!(
                    parse_dyed_block(&powder),
                    Some((DyedBlockFamily::ConcretePowder, out))
                );
                assert_eq!(
                    harden_concrete_powder(&powder, true),
                    Some(out.concrete_block())
                );
            }
        }
    }
}
