//! Integration tests for `mw-mod-storage`: manifest, parts, storage array lifecycle,
//! pumped and river sites, save/load rejection, determinism, and 64-bit far coordinates.

use mw_machine::{Factory, Plant};
use mw_mod_storage::{Part, Parts, PumpedSite, RiverSite, StorageSite, MANIFEST};
use mw_power::{GreedyAllocator, Grid};
use mw_runtime::{SemVer, Writer};
use mw_structure::array_blueprint::{
    array_block_names, energy_port_names, ARRAY_CELLS, ARRAY_CONTROLLER, ARRAY_SHELLS,
};
use mw_structure::{Facing, Formed};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};

const FAR_X: Coord = 100_000_000_000;
const FAR_Y: Coord = 12;
const FAR_Z: Coord = -200_000_000_000;

fn far_pos(dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, FAR_Y + dy, FAR_Z + dz)
}

fn make_factory() -> Factory {
    let grid = Grid::new(Default::default());
    Factory::new(Plant::new(grid, Box::new(GreedyAllocator)))
}

fn full_registry() -> Registry {
    let mut reg = Registry::new();
    let extras = [
        "base:pumped_station_controller_t2",
        "base:pump_unit_t2",
        "base:turbine_unit_t2",
        "base:pump_unit_large_t4",
        "base:turbine_unit_large_t4",
        "base:reservoir_gauge",
        "base:dam_wall_block",
        "base:water",
    ];
    for name in array_block_names()
        .into_iter()
        .chain(extras.map(String::from))
    {
        if reg.lookup(&name).is_none() {
            reg.register(BlockDef::solid(&name, 0)).unwrap();
        }
    }
    reg
}

fn id(reg: &Registry, name: &str) -> BlockId {
    reg.lookup(name).expect(name)
}

fn stored_at(f: &Factory, pos: BlockPos) -> u64 {
    f.plant.grid().stored(f.power.site_store(pos).unwrap())
}

fn load_around(world: &mut World, center: BlockPos) {
    let c = center.chunk();
    for k in 0..27_i64 {
        let cp = mw_world::ChunkPos::new(c.x + k % 3 - 1, c.y + (k / 3) % 3 - 1, c.z + k / 9 - 1);
        if !world.is_loaded(cp) {
            world.insert_chunk(cp, Chunk::filled(AIR));
        }
    }
}

fn formed_at(cells: Vec<BlockPos>) -> Formed {
    let ports = Vec::new();
    Formed {
        facing: Facing::North,
        segments: 0,
        cells,
        ports,
    }
}

fn place_array(w: &mut World, reg: &Registry, big: &str, small: &str) -> Vec<BlockPos> {
    let cells = [0, 1, 2, 3, 4].map(|dx| far_pos(dx, 0, 0)).to_vec();
    load_around(w, cells[0]);
    let hi = ARRAY_SHELLS[ARRAY_SHELLS.len() - 1];
    let defs = [ARRAY_CONTROLLER, ARRAY_CELLS[0], hi, big, small];
    for (&p, name) in cells.iter().zip(defs) {
        w.set_block(p, id(reg, name));
    }
    cells
}

#[test]
fn manifest_and_part_registration() {
    assert_eq!(MANIFEST.id, "storage");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["storage"]);
    assert_eq!(
        MANIFEST.domains,
        &["workshop_storage", "workshop_pumped", "workshop_river"]
    );
    let empty = Registry::new();
    assert!(StorageSite::blueprint(&empty).is_none());
    assert!(StorageSite::energy_port_blocks(&empty).is_empty());
    assert!(PumpedSite::terminal_blocks(&empty).is_empty());
    assert!(RiverSite::terminal_blocks(&empty).is_empty());
    let reg = full_registry();
    assert!(StorageSite::blueprint(&reg).is_some());
    assert!(!StorageSite::energy_port_blocks(&reg).is_empty());
    assert_eq!(PumpedSite::terminal_blocks(&reg).len(), 4);
    assert_eq!(RiverSite::terminal_blocks(&reg).len(), 1);
    let parts = Parts::new(&reg);
    assert_eq!(parts.controller, Some(id(&reg, ARRAY_CONTROLLER)));
    assert!(matches!(
        parts.part(id(&reg, ARRAY_CELLS[0])),
        Some(Part::Cell { .. })
    ));
    assert!(matches!(
        parts.part(id(&reg, ARRAY_SHELLS[0])),
        Some(Part::Shell(_))
    ));
    assert!(matches!(
        parts.part(StorageSite::energy_port_blocks(&reg)[0]),
        Some(Part::Port { .. })
    ));
}

#[test]
fn storage_site_lifecycle_multi_port_and_charge_mode() {
    let reg = full_registry();
    let mut world = World::new();
    let mut factory = make_factory();
    let mut site = StorageSite::new(&reg);
    let ports = energy_port_names();
    let big = ports
        .iter()
        .find(|n| n.ends_with("_w4"))
        .unwrap_or(&ports[0]);
    let small = ports
        .iter()
        .find(|n| n.ends_with("_w1"))
        .unwrap_or(&ports[0]);
    let cells = place_array(&mut world, &reg, big, small);
    let (ctl, cell, shell, port_big, port_small) =
        (cells[0], cells[1], cells[2], cells[3], cells[4]);
    let events = world.drain_events();
    let formed = |p| (p == ctl).then(|| formed_at(cells.clone()));

    site.apply(&mut factory, &world, &events, formed);
    assert_eq!(site.count(), 1);
    assert_eq!(site.charges_from_any(ctl), Some(false));
    assert_eq!(site.charges_from_any(far_pos(9, 0, 0)), None);
    assert!(!site.set_charge_from_any(&mut factory, far_pos(9, 0, 0), true));

    let primary = factory.power.site_store(port_big).expect("primary port");
    let secondary = factory
        .power
        .site_store(port_small)
        .expect("secondary port");
    assert_ne!(secondary, primary);
    factory.plant.grid_mut().set_stored(primary, 5000);
    assert_eq!(factory.plant.grid().stored(secondary), 5000);
    assert!(site.set_charge_from_any(&mut factory, ctl, true));
    assert_eq!(site.charges_from_any(ctl), Some(true));
    assert!(site.set_charge_from_any(&mut factory, ctl, true));
    assert_eq!(stored_at(&factory, port_big), 5000);

    // Lower shell below high-tier cell requirement detaches site but keeps energy.
    world.set_block(shell, id(&reg, ARRAY_SHELLS[0]));
    world.set_block(cell, id(&reg, ARRAY_CELLS[ARRAY_CELLS.len() - 1]));
    let ev = world.drain_events();
    site.apply(&mut factory, &world, &ev, formed);
    assert_eq!(site.count(), 0);

    // Restoring valid shell and cell restores both energy and charge mode.
    world.set_block(shell, id(&reg, ARRAY_SHELLS[ARRAY_SHELLS.len() - 1]));
    world.set_block(cell, id(&reg, ARRAY_CELLS[0]));
    let ev = world.drain_events();
    site.apply(&mut factory, &world, &ev, formed);
    assert_eq!(site.count(), 1);
    assert_eq!(site.charges_from_any(ctl), Some(true));
    assert_eq!(stored_at(&factory, port_big), 5000);

    // Removing the controller clears charge_any.
    world.set_block(ctl, AIR);
    let ev = world.drain_events();
    site.apply(&mut factory, &world, &ev, |_| None);
    assert_eq!(site.count(), 0);
    world.set_block(ctl, id(&reg, ARRAY_CONTROLLER));
    let ev = world.drain_events();
    site.apply(&mut factory, &world, &ev, formed);
    assert_eq!(site.charges_from_any(ctl), Some(false));
}

#[test]
fn storage_site_save_load_roundtrip_and_rejection() {
    let reg = full_registry();
    let mut world = World::new();
    let mut factory = make_factory();
    let mut site = StorageSite::new(&reg);
    let port_name = energy_port_names()[0].clone();
    let cells = place_array(&mut world, &reg, &port_name, &port_name);
    let (ctl, port) = (cells[0], cells[3]);
    let events = world.drain_events();
    let formed = |p| (p == ctl).then(|| formed_at(cells.clone()));
    site.apply(&mut factory, &world, &events, formed);
    let idx = factory.power.site_store(port).unwrap();
    factory.plant.grid_mut().set_stored(idx, 3210);
    assert!(site.set_charge_from_any(&mut factory, ctl, true));

    let saved = site.save(&factory);
    let mut restored = StorageSite::new(&reg);
    restored.load(&saved).unwrap();

    let (mut bad_flag, mut dup, mut trailing) = (Writer::new(), Writer::new(), saved.clone());
    bad_flag.u8(2).u32(1).pos(ctl).u64(1).u8(2);
    dup.u8(2).u32(2).pos(ctl).u64(1).u8(0).pos(ctl).u64(2).u8(0);
    trailing.push(0xAA);
    let (bad_flag, dup) = (bad_flag.finish(), dup.finish());
    assert!(restored.load(&[]).is_err() && restored.load(&[99]).is_err());
    assert!(restored.load(&bad_flag).is_err() && restored.load(&dup).is_err());
    assert!(restored.load(&trailing).is_err());

    let mut factory2 = make_factory();
    restored.apply(&mut factory2, &world, &events, formed);
    assert_eq!(restored.charges_from_any(ctl), Some(true));
    assert_eq!(stored_at(&factory2, port), 3210);
}

#[test]
fn pumped_and_river_determinism_and_save_rejection() {
    let reg = full_registry();
    let set_all = |w: &mut World, items: &[(BlockPos, &str)]| {
        for &(p, name) in items {
            w.set_block(p, id(&reg, name));
        }
        w.drain_events()
    };
    let ctl = far_pos(0, 0, 0);
    let pumped = [
        (ctl, "base:pumped_station_controller_t2"),
        (far_pos(1, 0, 0), "base:pump_unit_t2"),
        (far_pos(-1, 0, 0), "base:turbine_unit_t2"),
        (far_pos(0, 2, 0), "base:water"),
        (far_pos(1, 2, 0), "base:water"),
    ];
    let run_pumped = |steps: &[u64]| {
        let (mut world, mut factory) = (World::new(), make_factory());
        let mut site = PumpedSite::install(&mut factory, &reg);
        load_around(&mut world, ctl);
        let ev = set_all(&mut world, &pumped);
        site.apply(&mut factory, &world, &ev, &ev);
        for &t in steps {
            factory.plant.advance_to(t).unwrap();
        }
        (factory, site)
    };
    let (f1, p1) = run_pumped(&[1000]);
    let (f2, mut p2) = run_pumped(&[250, 500, 750, 1000]);
    let r = p1.readout(&f1, ctl).unwrap();
    assert!(r.formed && r.water == 2 && r.head == 2 && r.round_trip_permille > 0);
    assert_eq!(Some(r), p2.readout(&f2, ctl));
    let psaved = p1.save(&f1);
    assert_eq!(psaved, p2.save(&f2));
    let mut pbad = psaved.clone();
    pbad.push(1);
    assert!(p2.load(&[]).is_err() && p2.load(&[99]).is_err() && p2.load(&pbad).is_err());
    p2.load(&psaved).unwrap();

    let river = [
        (ctl, "base:reservoir_gauge"),
        (far_pos(1, 0, 0), "base:turbine_unit_t2"),
        (far_pos(-1, 0, 0), "base:dam_wall_block"),
        (far_pos(-1, 0, 1), "base:water"),
        (far_pos(-1, 0, -1), "base:water"),
    ];
    let run_river = |steps: &[u64]| {
        let (mut world, mut factory) = (World::new(), make_factory());
        let mut site = RiverSite::install(&mut factory, &reg);
        load_around(&mut world, ctl);
        let ev = set_all(&mut world, &river);
        site.apply(&mut factory, &world, &ev, &ev);
        assert_eq!(site.readout(ctl), site.gauges().readout(ctl));
        for &t in steps {
            factory.plant.advance_to(t).unwrap();
        }
        site
    };
    let r1 = run_river(&[2000]);
    let mut r2 = run_river(&[500, 1000, 1500, 2000]);
    let out1 = r1.readout(ctl).unwrap();
    assert_eq!(out1.turbines, 1);
    assert_eq!(Some(out1), r2.readout(ctl));
    let rsaved = r1.save();
    assert_eq!(rsaved, r2.save());
    let mut rbad = rsaved.clone();
    rbad.push(1);
    assert!(r2.load(&[]).is_err() && r2.load(&[99]).is_err() && r2.load(&rbad).is_err());
    r2.load(&rsaved).unwrap();
    let out2 = r2.readout(ctl).unwrap();
    assert_eq!((out2.water, out2.capacity), (out1.water, out1.capacity));
}
