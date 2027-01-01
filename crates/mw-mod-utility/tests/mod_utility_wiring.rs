//! 园区管廊端到端接线测试：清单与目录、生命周期与变体识别、优先级、步长确定性、存档往返与高 64 位坐标。

use mw_mod_utility::{
    class_of, coal_value, Account, Class, Ledger, ParkView, Part, Reading, Short, UtilitySite,
    CATALOG, MANIFEST, SIGNALS, SLICE_MS,
};
use mw_runtime::SemVer;
use mw_utility_net::{solve, Bore, Holder, Inlet, Outlet, Pipe, Wrap};
use mw_world::{
    put_pos, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Coord, LocalPos, Registry, StateKind,
    World, WorldEvent,
};
use std::collections::{BTreeMap, BTreeSet};

const HIGH_X: Coord = 1_i64 << 40;
const HIGH_Z: Coord = -(1_i64 << 41);

fn reg_blocks() -> (Registry, [BlockId; 5]) {
    let mut r = Registry::new();
    let s = |r: &mut Registry, n, t| r.register(BlockDef::solid(n, t)).unwrap();
    let stone = s(&mut r, "base:stone", 1);
    let pipe = s(&mut r, "base:park_pipe", 2);
    let inlet_def = BlockDef::solid("base:park_inlet", 3);
    let inlet = r.register_stateful(inlet_def, StateKind::Facing4).unwrap();
    let outlet = s(&mut r, "base:park_outlet", 4);
    let holder = s(&mut r, "base:gas_holder", 5);
    (r, [pipe, inlet, outlet, holder, stone])
}

fn put(pos: BlockPos, new: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged {
        pos,
        old: BlockId(0),
        new,
    }
}

fn acct(delivered: u64, lost: u64, vented: u64) -> Account {
    Account {
        delivered,
        lost,
        vented,
    }
}

#[test]
fn manifest_catalog_signals_and_classification() {
    assert_eq!(MANIFEST.id, "utility");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["utility"]);
    assert_eq!(MANIFEST.domains, &["workshop_utility"]);
    assert_eq!(SLICE_MS, 1_000);
    let cats: BTreeSet<_> = CATALOG.iter().map(|(n, _)| *n).collect();
    assert_eq!((CATALOG.len(), cats.len()), (7, 7));
    let lag = Pipe {
        bore: Bore::Large,
        wrap: Wrap::Lagged,
    };
    assert!(CATALOG.contains(&("park_main_lagged", Part::Pipe(lag))));
    let sigs: BTreeSet<_> = SIGNALS.iter().copied().collect();
    assert_eq!((SIGNALS.len(), sigs.len()), (10, 10));
    assert!(SIGNALS.iter().all(|s| s.starts_with("park:")));
    assert_eq!(class_of("hp_steam"), Some(Class::HighSteam));
    assert_eq!(class_of("steam"), Some(Class::Steam));
    assert_eq!(class_of("hot_water"), Some(Class::HotWater));
    assert_eq!(class_of("soft_water"), Some(Class::HotWater));
    assert_eq!(class_of("compressed_air"), Some(Class::Air));
    let gases = concat!(
        "coal_gas clean_coal_gas top_gas converter_gas hydrogen nitrogen ",
        "oxygen argon light_gas biogas shifted_gas syngas cracked_gas exhaust_gas"
    );
    assert!(gases.split(' ').all(|g| class_of(g) == Some(Class::Gas)));
    assert_eq!(class_of("unknown"), None);
    assert_eq!(coal_value("hp_steam"), 400);
    assert_eq!(coal_value("coal_gas"), 1_800);
    assert_eq!(coal_value("unknown"), 0);
}

#[test]
fn ledger_coal_and_view_defaults() {
    let mut ledger = Ledger::default();
    assert_eq!(ledger.coal(), 0);
    ledger
        .accounts
        .insert("hp_steam".into(), acct(11_000, 500, 0));
    ledger
        .accounts
        .insert("hydrogen".into(), acct(2_000, 0, 300));
    ledger
        .accounts
        .insert("unlisted".into(), acct(999_999, 0, 0));
    // (11_000*400/1_000 + 2_000*1_800/1_000) / 1_100 = 8_000 / 1_100 = 7
    assert_eq!(ledger.coal(), 7);
    let mut huge = Ledger::default();
    huge.accounts
        .insert("coal_gas".into(), acct(u64::MAX, 0, 0));
    let _ = huge.coal();
    assert_eq!(Reading::default().moved, 0);
    let v = ParkView {
        part: Part::Outlet,
        priority: 2,
        fluid: Some("steam".into()),
        moved: 250,
        short: Some(Short::Bore),
        level: None,
        ledger: vec![],
        coal: ledger.coal(),
    };
    assert_eq!((v.part, v.priority, v.coal), (Part::Outlet, 2, 7));
}

#[test]
fn lifecycle_variants_chunk_events_and_priority() {
    let (reg, [pipe, inlet, outlet, holder, stone]) = reg_blocks();
    let mut site = UtilitySite::new(&reg);
    let mut world = World::new();
    let (pp, pi) = (BlockPos::new(0, 4, 0), BlockPos::new(1, 4, 0));
    let (po, ph) = (BlockPos::new(2, 4, 0), BlockPos::new(3, 4, 0));
    let pe = BlockPos::new(9, 4, 9);
    let in_s = BlockId(inlet.0 + 2);
    let ev = [
        put(pp, pipe),
        put(pi, in_s),
        put(po, outlet),
        put(ph, holder),
    ];
    site.apply(&world, &ev);
    assert_eq!((site.station(pp), site.station(pe)), (None, None));
    assert_eq!(site.station(pi), Some(Part::Inlet));
    assert_eq!(site.station(po), Some(Part::Outlet));
    assert_eq!(site.station(ph), Some(Part::Holder));
    assert_eq!(site.inlets().collect::<Vec<_>>(), vec![pi]);
    assert_eq!(site.priority(po), 1);
    assert!([pe, pp, pi, ph]
        .into_iter()
        .all(|p| !site.cycle_priority(p)));
    assert!(site.take_milestones().is_empty());
    assert!((0..3).all(|_| site.cycle_priority(po)));
    assert_eq!(site.priority(po), 1);
    assert_eq!(site.take_milestones(), vec!["priority"; 3]);
    assert!(site.take_milestones().is_empty());
    let c0 = ChunkPos::new(0, 0, 0);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 4, 0), in_s);
    chunk.set(LocalPos::new(4, 4, 0), pipe);
    world.insert_chunk(c0, chunk);
    site.apply(&world, &[WorldEvent::ChunkUnloaded(c0)]);
    assert_eq!(site.station(po), Some(Part::Outlet));
    let loads = [
        WorldEvent::ChunkLoaded(ChunkPos::new(5, 0, 5)),
        WorldEvent::ChunkLoaded(c0),
    ];
    site.apply(&world, &loads);
    assert_eq!(site.station(pi), Some(Part::Inlet));
    assert_eq!((site.station(po), site.station(ph)), (None, None));
    let rm = WorldEvent::BlockChanged {
        pos: pi,
        old: in_s,
        new: stone,
    };
    site.apply(&world, &[rm]);
    assert!(site.station(pi).is_none() && site.inlets().next().is_none());
}

#[test]
fn slice_left_and_step_determinism() {
    let (reg, [pipe_id, inlet, outlet, _, _]) = reg_blocks();
    let empty = UtilitySite::new(&reg);
    assert_eq!(
        (empty.slice_left(0), empty.slice_left(999)),
        (u64::MAX, u64::MAX)
    );
    let p = [0, 1, 2].map(|x| BlockPos::new(x, 2, 0));
    let world = World::new();
    let (mut a, mut c) = (UtilitySite::new(&reg), UtilitySite::new(&reg));
    a.apply(
        &world,
        &[put(p[0], inlet), put(p[1], pipe_id), put(p[2], outlet)],
    );
    c.apply(
        &world,
        &[put(p[2], outlet), put(p[1], pipe_id), put(p[0], inlet)],
    );
    assert_eq!(a.save(), c.save());
    let m = 1_000 - u64::MAX % 1_000;
    for (now, left) in [
        (0, 1_000),
        (1, 999),
        (999, 1),
        (1_000, 1_000),
        (u64::MAX, m),
    ] {
        assert_eq!(a.slice_left(now), left, "now={now}");
    }
    let pipe = Pipe {
        bore: Bore::Small,
        wrap: Wrap::Lagged,
    };
    let pipes = BTreeMap::from([([1, 2, 0], pipe)]);
    let ins = [Inlet {
        at: [0, 2, 0],
        fluid: 1,
        ml: 600,
    }];
    let outs = [Outlet {
        at: [2, 2, 0],
        holds: None,
        space: 1_000,
        priority: 0,
    }];
    let hlds = [Holder {
        at: [1, 3, 0],
        fluid: None,
        stored: 0,
        capacity: 1_000,
    }];
    let r1 = solve(&pipes, |_| Some(Class::Steam), &ins, &outs, &hlds);
    let r2 = solve(&pipes, |_| Some(Class::Steam), &ins, &outs, &hlds);
    assert_eq!((&r1.taken, &r1.given), (&r2.taken, &r2.given));
    assert_eq!((&r1.stored, &r1.vented), (&r2.stored, &r2.vented));
    let lost: u64 = r1.nets.iter().map(|n| n.lost).sum();
    assert_eq!(
        r1.taken[0],
        r1.given[0].0 + r1.stored[0].0 + r1.vented[0] + lost
    );
}

#[test]
fn save_load_roundtrip_unknown_part_skip_and_errors() {
    let (reg, [pipe, inlet, outlet, _, _]) = reg_blocks();
    let world = World::new();
    let ps = [0, 1, 2, 3].map(|dx| BlockPos::new(HIGH_X + dx, 5, HIGH_Z));
    let mut site = UtilitySite::new(&reg);
    let ev = [
        put(ps[0], inlet),
        put(ps[1], pipe),
        put(ps[2], outlet),
        put(ps[3], outlet),
    ];
    site.apply(&world, &ev);
    assert!(site.cycle_priority(ps[2]) && site.cycle_priority(ps[3]) && site.cycle_priority(ps[3]));
    let raw = site.save();
    let mut restored = UtilitySite::new(&reg);
    restored.load(&raw).unwrap();
    assert_eq!(restored.save(), raw);
    assert_eq!((restored.priority(ps[2]), restored.priority(ps[3])), (2, 0));

    let mut bytes = vec![1u8];
    bytes.extend(42u64.to_le_bytes());
    bytes.extend(2u64.to_le_bytes());
    for (pos, name, prio) in [(ps[0], "removed_part", 1u8), (ps[2], "park_outlet", 5u8)] {
        put_pos(&mut bytes, pos);
        bytes.push(name.len() as u8);
        bytes.extend(name.as_bytes());
        bytes.push(prio);
    }
    bytes.push(5);
    bytes.extend(b"steam");
    [1_200u64, 40, 15]
        .iter()
        .for_each(|n| bytes.extend(n.to_le_bytes()));
    let mut parsed = UtilitySite::new(&reg);
    parsed.load(&bytes).unwrap();
    assert_eq!(parsed.station(ps[0]), None);
    assert_eq!(parsed.station(ps[2]), Some(Part::Outlet));
    assert_eq!(parsed.priority(ps[2]), 2);
    assert_eq!(parsed.ledger().accounts["steam"].delivered, 1_200);
    let snap = parsed.save();
    let trunc = &bytes[..bytes.len() - 1];
    for bad in [&[][..], &[0], &[2], &[255], &[1, 0, 0], trunc] {
        assert!(parsed.load(bad).is_err());
    }
    assert_eq!(parsed.save(), snap);
}

#[test]
fn high_64bit_coord_chunk_loaded_and_save() {
    let (reg, [_, inlet, outlet, _, _]) = reg_blocks();
    let cp = ChunkPos::new(1_i64 << 36, 0, -(1_i64 << 36));
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 3, 4), inlet);
    chunk.set(LocalPos::new(3, 3, 4), outlet);
    let mut world = World::new();
    world.insert_chunk(cp, chunk);
    let mut site = UtilitySite::new(&reg);
    site.apply(&world, &[WorldEvent::ChunkLoaded(cp)]);
    let (pi, po) = (cp.origin().offset([2, 3, 4]), cp.origin().offset([3, 3, 4]));
    assert!(pi.x > i64::from(i32::MAX) && pi.z < i64::from(i32::MIN));
    assert_eq!(site.inlets().collect::<Vec<_>>(), vec![pi]);
    assert!(site.cycle_priority(po));
    let mut reloaded = UtilitySite::new(&reg);
    reloaded.load(&site.save()).unwrap();
    assert_eq!(reloaded.station(pi), Some(Part::Inlet));
    assert_eq!(reloaded.priority(po), 2);
}
