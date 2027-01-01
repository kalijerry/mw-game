use mw_machine::{Factory, Plant};
use mw_mod_endgame_site::{
    aid_offset, chiller_offset, hatch_blocks, rail_offsets, sample_yields_for_level,
    terminal_blocks, yield_multiplier_for_level, CatalystIds, CatalystSite, DrillSite, EndgameSite,
    GravityIds, GravitySite, ResolverIds, ResolverSite, Side, StarForgeIds, StarForgeSite,
    VaultSite, WarpGateIds, WarpGateSite, CATALYST_SMELTS, COLLECTOR_BLOCK, DRILL_BLOCKS,
    GRAVITY_CHARGES, GRAVITY_PRESS, GRAVITY_RINGS, HOLD_MAX, MANIFEST, SAMPLE_YIELDS,
    STAR_FORGE_SMELT, UNIT_POWER, WARP_GATE_CORE,
};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, Coord, Registry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

fn empty_factory() -> Factory {
    Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ))
}

fn collector_registry() -> (Registry, BlockId) {
    let mut reg = Registry::new();
    let collector = reg.register(BlockDef::solid(COLLECTOR_BLOCK, 1)).unwrap();
    (reg, collector)
}

fn block_changed(pos: BlockPos, old: BlockId, new: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged { pos, old, new }
}

#[test]
fn manifest_declares_unique_domains_and_empty_conflicts() {
    assert_eq!(MANIFEST.id, "endgame_site");
    assert!(MANIFEST.deps.is_empty());
    assert!(MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["endgame_site"]);
    let unique: BTreeSet<&str> = MANIFEST.domains.iter().copied().collect();
    assert_eq!(unique.len(), MANIFEST.domains.len());
    assert_eq!(unique.len(), 8);
    assert!(unique.contains("workshop_endgame_site"));
    assert!(unique.contains("workshop_vault_tower"));
    assert!(unique.contains("workshop_resolver"));
    assert!(unique.contains("workshop_bulk_drill"));
    assert!(unique.contains("workshop_star_forge"));
    assert!(unique.contains("workshop_catalyst_forge"));
    assert!(unique.contains("workshop_warp_gate"));
    assert!(unique.contains("workshop_gravity_press"));
    const {
        assert!(HOLD_MAX > 0);
        assert!(UNIT_POWER > 0);
    }
}

#[test]
fn endgame_site_lifecycle_large_coords_and_save_validation() {
    let (reg, collector) = collector_registry();
    let far_x: Coord = Coord::from(i32::MAX) + 256;
    let pos_a = BlockPos::new(12, 4, 8);
    let pos_b = BlockPos::new(far_x, 9, -15);

    let mut factory = empty_factory();
    let before_clients = factory.plant.client_count();
    let mut site = EndgameSite::install(&mut factory, &reg);
    assert_eq!(factory.plant.client_count(), before_clients + 1);
    assert_eq!(site.count(), 0);
    assert_eq!(site.reading(pos_a), None);

    let mut world = World::new();
    world.insert_chunk(pos_a.chunk(), Chunk::default());
    world.insert_chunk(pos_b.chunk(), Chunk::default());
    world.set_block(pos_a, collector);
    world.set_block(pos_b, collector);

    let place = [
        block_changed(pos_a, BlockId(0), collector),
        block_changed(pos_b, BlockId(0), collector),
    ];
    site.apply(&mut factory, &world, &place);
    assert_eq!(site.count(), 2);
    assert_eq!(site.reading(pos_a), Some((0, 0)));
    assert_eq!(site.reading(pos_b), Some((0, 0)));

    let saved = site.save(&factory);
    assert!(site.load(&[]).is_err());
    assert!(site.load(&[255]).is_err());
    let mut trailing = saved.clone();
    trailing.push(0xAA);
    assert!(site.load(&trailing).is_err());
    assert!(site.load(&saved[..saved.len() - 1]).is_err());
    assert_eq!(site.count(), 2);

    let mut restored_factory = empty_factory();
    let mut restored = EndgameSite::install(&mut restored_factory, &reg);
    restored.load(&saved).unwrap();
    assert_eq!(restored.count(), 0);
    restored.apply(&mut restored_factory, &world, &place);
    assert_eq!(restored.count(), 2);
    assert_eq!(restored.reading(pos_b), Some((0, 0)));

    let mut drained = Vec::new();
    restored.drain(|p, n| {
        drained.push((p, n));
        n
    });
    assert!(drained.is_empty());

    world.set_block(pos_a, BlockId(0));
    site.apply(
        &mut factory,
        &world,
        &[block_changed(pos_a, collector, BlockId(0))],
    );
    assert_eq!(site.count(), 1);
    assert_eq!(site.reading(pos_a), None);
    assert_eq!(site.reading(pos_b), Some((0, 0)));
}

#[test]
fn endgame_site_save_bytes_are_deterministic_across_instances() {
    let (reg, collector) = collector_registry();
    let p1 = BlockPos::new(100, 6, -40);
    let p2 = BlockPos::new(Coord::from(i32::MIN) - 10, 3, 20);
    let mut world = World::new();
    world.insert_chunk(p1.chunk(), Chunk::default());
    world.insert_chunk(p2.chunk(), Chunk::default());
    world.set_block(p1, collector);
    world.set_block(p2, collector);
    let ev = [
        block_changed(p1, BlockId(0), collector),
        block_changed(p2, BlockId(0), collector),
    ];

    let mut f1 = empty_factory();
    let mut s1 = EndgameSite::install(&mut f1, &reg);
    s1.apply(&mut f1, &world, &ev);

    let mut f2 = empty_factory();
    let mut s2 = EndgameSite::install(&mut f2, &reg);
    s2.apply(&mut f2, &world, &ev);

    assert_eq!(s1.save(&f1), s2.save(&f2));
}

#[test]
fn vault_site_empty_blueprint_and_save_round_trip() {
    let (reg, _) = collector_registry();
    let factory = empty_factory();
    let mut vault = VaultSite::new(&reg);
    assert!(VaultSite::blueprint(&reg).is_none());
    assert_eq!(vault.count(), 0);
    assert!(!vault.has_full_tower(&factory));
    assert_eq!(vault.reading(&factory, BlockPos::new(0, 0, 0)), None);

    let saved = vault.save(&factory);
    assert!(vault.load(&[]).is_err());
    assert!(vault.load(&[99]).is_err());
    let mut trailing = saved.clone();
    trailing.push(1);
    assert!(vault.load(&trailing).is_err());
    assert!(vault.load(&saved).is_ok());
    assert_eq!(vault.count(), 0);
}

#[test]
fn drill_site_lifecycle_save_load_and_reject_corrupt() {
    let mut reg = Registry::new();
    let drill_id = reg.register(BlockDef::solid(DRILL_BLOCKS[0], 1)).unwrap();
    let root = reg.register(BlockDef::solid("base:ore_root_1", 1)).unwrap();
    let veins = BTreeMap::from([(root, vec![(101u32, 3), (102u32, 1)])]);

    let mut factory = empty_factory();
    let mut site = DrillSite::install(&mut factory, &reg, veins);
    let pos = BlockPos::new(6, 5, 6);
    let mut world = World::new();
    world.insert_chunk(pos.chunk(), Chunk::default());
    world.set_block(pos.offset([0, -1, 0]), root);
    world.set_block(pos, drill_id);

    site.apply(
        &mut factory,
        &world,
        &[block_changed(pos, BlockId(0), drill_id)],
    );
    assert_eq!(site.held(pos), Some(vec![(101, 0), (102, 0)]));
    assert!(!site.drilling(pos));

    let saved = site.save(&factory);
    assert!(site.load(&[]).is_err());
    assert!(site.load(&[0]).is_err());
    let mut trailing = saved.clone();
    trailing.push(0);
    assert!(site.load(&trailing).is_err());
    assert!(site.load(&saved).is_ok());
    assert_eq!(site.held(pos), Some(vec![(101, 0), (102, 0)]));

    world.set_block(pos, BlockId(0));
    site.apply(
        &mut factory,
        &world,
        &[block_changed(pos, drill_id, BlockId(0))],
    );
    assert_eq!(site.held(pos), None);
}

#[test]
fn all_site_modules_install_and_validate_save_headers() {
    let (reg, _) = collector_registry();
    let mut factory = empty_factory();
    let base_clients = factory.plant.client_count();

    let mut gravity = GravitySite::install(&mut factory, &reg, GravityIds::default());
    let mut catalyst = CatalystSite::install(&mut factory, &reg, CatalystIds::default());
    let mut resolver = ResolverSite::install(&mut factory, &reg, ResolverIds::default());
    let mut star_forge = StarForgeSite::install(&mut factory, &reg, StarForgeIds::default());
    let mut warp_gate = WarpGateSite::install(&mut factory, &reg, WarpGateIds::default());

    assert!(factory.plant.client_count() > base_clients);

    let g_bytes = gravity.save(&factory);
    assert!(gravity.load(&[]).is_err());
    assert!(gravity.load(&[99]).is_err());
    let mut g_bad = g_bytes.clone();
    g_bad.push(7);
    assert!(gravity.load(&g_bad).is_err());
    assert!(gravity.load(&g_bytes).is_ok());

    let c_bytes = catalyst.save();
    assert!(catalyst.load(&[]).is_err());
    assert!(catalyst.load(&[99]).is_err());
    assert!(catalyst.load(&c_bytes).is_ok());

    let r_bytes = resolver.save();
    assert!(resolver.load(&[]).is_err());
    assert!(resolver.load(&[99]).is_err());
    assert!(resolver.load(&r_bytes).is_ok());

    let sf_bytes = star_forge.save();
    assert!(star_forge.load(&[]).is_err());
    assert!(star_forge.load(&[99]).is_err());
    assert!(star_forge.load(&sf_bytes).is_ok());

    let wg_bytes = warp_gate.save();
    assert!(warp_gate.load(&[]).is_err());
    assert!(warp_gate.load(&[99]).is_err());
    assert!(warp_gate.load(&wg_bytes).is_ok());
}

#[test]
fn arm_blocks_separate_terminals_from_hatches() {
    let mut reg = Registry::new();
    let collector = reg.register(BlockDef::solid(COLLECTOR_BLOCK, 1)).unwrap();
    let drill = reg.register(BlockDef::solid(DRILL_BLOCKS[0], 1)).unwrap();
    let press = reg.register(BlockDef::solid(GRAVITY_PRESS, 1)).unwrap();
    let gate = reg.register(BlockDef::solid(WARP_GATE_CORE, 1)).unwrap();
    let hatch = reg
        .register(BlockDef::solid("base:star_forge_item_in", 1))
        .unwrap();

    let terminals: BTreeSet<BlockId> = terminal_blocks(&reg).into_iter().collect();
    let hatches: BTreeSet<BlockId> = hatch_blocks(&reg).into_iter().collect();

    assert!(terminals.contains(&collector));
    assert!(terminals.contains(&drill));
    assert!(terminals.contains(&press));
    assert!(terminals.contains(&gate));
    assert!(hatches.contains(&hatch));
    assert!(terminals.is_disjoint(&hatches));
}

#[test]
fn yield_tables_and_aid_offsets_keep_invariants() {
    assert_eq!(yield_multiplier_for_level(3), 1);
    assert_eq!(yield_multiplier_for_level(4), 2);
    assert_eq!(yield_multiplier_for_level(5), 3);
    assert_eq!(yield_multiplier_for_level(6), 4);
    assert_eq!(yield_multiplier_for_level(7), 6);
    for (idx, &(key, base_n)) in SAMPLE_YIELDS.iter().enumerate() {
        let scaled = sample_yields_for_level(7);
        assert_eq!(scaled[idx], (key, base_n * 6));
    }

    assert!(!CATALYST_SMELTS.is_empty());
    assert_eq!(GRAVITY_RINGS.len(), GRAVITY_CHARGES.len());
    assert!(!STAR_FORGE_SMELT.is_empty());

    let rails: BTreeSet<_> = rail_offsets().collect();
    assert_eq!(rails.len(), 16);
    assert!(rails
        .iter()
        .all(|&[x, y, z]| y == -1 && x.abs().max(z.abs()) == 2));

    let sides = [Side::North, Side::East, Side::South, Side::West];
    let cranes: BTreeSet<_> = sides.into_iter().map(aid_offset).collect();
    let chillers: BTreeSet<_> = sides.into_iter().map(chiller_offset).collect();
    assert_eq!(cranes.len(), 4);
    assert_eq!(chillers.len(), 4);
    assert!(cranes.is_disjoint(&chillers));
}
