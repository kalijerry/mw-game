use std::collections::BTreeMap;

use mw_mod_rail::{
    wagon_for, Cargo, Loco, RailSite, Rules, Stall, StationIo, Wagon, KEYS, LOCOS, MANIFEST,
    MAX_LINE, MAX_NEED, MAX_SLOT, SUBSTATION_POWER, WAGONS,
};
use mw_runtime::{coord, Coord, SemVer};
use mw_world::{
    BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry, World, WorldEvent, AIR,
};

const ORE: u32 = 100;
const PLATE: u32 = 101;
const COAL: u32 = 102;
const ASH: u32 = 103;
const DIESEL: u32 = 2;
const RULES: Rules = Rules {
    locos: [1, 2, 3],
    wagons: [11, 12, 13, 14, 15],
    coal: COAL,
    ash: ASH,
    water: 1,
    diesel: DIESEL,
};

struct Rig {
    reg: Registry,
    world: World,
    site: RailSite,
}

impl Rig {
    fn new(chunk: ChunkPos) -> Self {
        let mut reg = Registry::new();
        for key in KEYS {
            let def = BlockDef::solid(&format!("base:{key}"), 1);
            reg.register(def).unwrap();
        }
        let mut world = World::new();
        world.insert_chunk(chunk, Chunk::filled(AIR));
        let _ = world.drain_events();
        let site = RailSite::new(&reg, RULES);
        Self { reg, world, site }
    }

    fn bid(&self, name: &str) -> mw_world::BlockId {
        self.reg.lookup(&format!("base:{name}")).unwrap()
    }

    fn put(&mut self, pos: BlockPos, name: &str) -> usize {
        let id = if name.is_empty() { AIR } else { self.bid(name) };
        self.world.set_block(pos, id);
        let events = self.world.drain_events();
        self.site.apply(&self.world, &events).len()
    }

    fn lay(&mut self, xs: std::ops::RangeInclusive<i64>, rail: &str) {
        for x in xs {
            self.put(bp(x, 3, 2), "gravel");
            self.put(bp(x, 4, 2), rail);
        }
    }
}

fn bp(x: i64, y: i64, z: i64) -> BlockPos {
    let c = |v| Coord::try_from(v).unwrap();
    BlockPos::new(c(x), c(y), c(z))
}

#[derive(Default)]
struct StubIo {
    stock: BTreeMap<[Coord; 3], Vec<(Cargo, u64)>>,
    arrived: BTreeMap<([Coord; 3], Cargo), u64>,
}

impl StationIo for StubIo {
    fn stock(&mut self, s: [Coord; 3]) -> Vec<(Cargo, u64)> {
        self.stock.get(&s).cloned().unwrap_or_default()
    }
    fn take(&mut self, s: [Coord; 3], cargo: Cargo, n: u64) -> u64 {
        let Some(entries) = self.stock.get_mut(&s) else {
            return 0;
        };
        let Some((_, have)) = entries.iter_mut().find(|(c, _)| *c == cargo) else {
            return 0;
        };
        let took = (*have).min(n);
        *have -= took;
        took
    }
    fn arrived(&mut self, s: [Coord; 3], cargo: Cargo) -> u64 {
        self.arrived.get(&(s, cargo)).copied().unwrap_or(0)
    }
    fn put(&mut self, s: [Coord; 3], cargo: Cargo, n: u64) -> u64 {
        *self.arrived.entry((s, cargo)).or_default() += n;
        n
    }
    fn class(&self, item: u32) -> Wagon {
        match item {
            ORE | COAL | ASH => Wagon::Bulk,
            PLATE => Wagon::Long,
            _ => Wagon::Container,
        }
    }
}

fn origin() -> ChunkPos {
    ChunkPos::new(coord(0), coord(0), coord(0))
}

#[test]
fn manifest_and_item_classification_wiring() {
    assert_eq!(MANIFEST.id, "rail");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["rail"]);
    assert_eq!(MANIFEST.domains, &["workshop_rail"]);
    assert_eq!((KEYS.len(), LOCOS.len(), WAGONS.len()), (13, 3, 5));
    assert_eq!(SUBSTATION_POWER, 400);
    for (key, food, want) in [
        ("berry_pie", true, Wagon::Cold),
        ("raw_meat", false, Wagon::Cold),
        ("river_fish", false, Wagon::Cold),
        ("steel_plate", false, Wagon::Long),
        ("iron_ingot", false, Wagon::Long),
        ("iron_ore", false, Wagon::Bulk),
        ("crushed_coal", false, Wagon::Bulk),
        ("gravel", false, Wagon::Bulk),
        ("circuit_board", false, Wagon::Container),
    ] {
        assert_eq!(wagon_for(key, food), want, "{key}");
    }
    let rig = Rig::new(origin());
    for (i, loco) in Loco::ALL.iter().enumerate() {
        assert_eq!(rig.site.loco_item(*loco), RULES.locos[i]);
    }
    for (i, wagon) in Wagon::ALL.iter().enumerate() {
        assert_eq!(rig.site.wagon_item(*wagon), RULES.wagons[i]);
    }
}

#[test]
fn station_setters_and_boundaries() {
    let mut rig = Rig::new(origin());
    let (st, empty) = (bp(2, 4, 2), bp(9, 4, 9));
    assert!(rig.site.view(empty).is_none());
    assert!(!rig.site.set_line(empty, 1) && !rig.site.set_slot(empty, 10));
    assert!(!rig.site.set_wait_full(empty, true) && !rig.site.set_priority(empty, true));
    assert!(!rig.site.set_takes(empty, 1) && !rig.site.set_need(empty, 64));
    assert_eq!(rig.put(st, "rail_station"), 0);
    assert_eq!(rig.site.stations().collect::<Vec<_>>(), vec![st]);
    let max_t = u8::try_from(Wagon::ALL.len()).unwrap();
    assert!(rig.site.set_line(st, MAX_LINE) && !rig.site.set_line(st, MAX_LINE + 1));
    assert!(rig.site.set_slot(st, MAX_SLOT) && !rig.site.set_slot(st, MAX_SLOT + 1));
    assert!(rig.site.set_wait_full(st, true) && rig.site.set_priority(st, true));
    assert!(rig.site.set_takes(st, max_t) && !rig.site.set_takes(st, max_t + 1));
    assert!(rig.site.set_need(st, MAX_NEED) && !rig.site.set_need(st, MAX_NEED + 1));
    let v = rig.site.view(st).unwrap();
    assert_eq!(
        (v.line, v.slot, v.need, v.takes),
        (MAX_LINE, MAX_SLOT, MAX_NEED, max_t)
    );
    assert!(v.full && v.priority && v.stall.is_none());
    rig.site.advance(1_000, &mut StubIo::default());
    assert_eq!(rig.site.view(st).unwrap().stall, Some(Stall::NoTrack));
    assert_eq!(rig.put(st, ""), 0);
    assert!(rig.site.view(st).is_none() && rig.site.stations().count() == 0);
}

#[test]
fn chunk_load_and_ballast_change_wiring() {
    let mut rig = Rig::new(origin());
    let cp = origin();
    let mut chunk = Chunk::filled(AIR);
    for (x, y, name) in [
        (2, 3, "gravel"),
        (2, 4, "rail_track"),
        (3, 4, "rail_station"),
        (4, 4, "rail_chute"),
        (5, 4, "rail_substation"),
    ] {
        chunk.set(LocalPos::new(x, y, 2), rig.bid(name));
    }
    rig.world.insert_chunk(cp, chunk);
    let events = rig.world.drain_events();
    assert!(rig.site.apply(&rig.world, &events).is_empty());
    assert_eq!(rig.site.stations().collect::<Vec<_>>(), vec![bp(3, 4, 2)]);
    assert_eq!(
        rig.site.substations().collect::<Vec<_>>(),
        vec![bp(5, 4, 2)]
    );
    rig.site.set_powered(bp(5, 4, 2), true);
    assert!(rig
        .site
        .apply(&rig.world, &[WorldEvent::ChunkUnloaded(cp)])
        .is_empty());
    assert_eq!(rig.site.stations().collect::<Vec<_>>(), vec![bp(3, 4, 2)]);
    assert_eq!(rig.put(bp(2, 3, 2), ""), 0);
    assert_eq!(rig.put(bp(5, 4, 2), "rail_station"), 0);
    assert_eq!(
        (rig.site.substations().count(), rig.site.stations().count()),
        (0, 2)
    );
}

#[test]
fn save_load_roundtrip_and_invalid_bytes() {
    let mut rig = Rig::new(origin());
    let (a, b, sub) = (bp(1, 4, 2), bp(6, 4, 2), bp(3, 4, 3));
    rig.put(a, "rail_station");
    rig.put(b, "rail_station");
    rig.put(sub, "rail_substation");
    rig.lay(2..=5, "rail_catenary");
    assert!(rig.site.set_line(a, 7) && rig.site.set_line(b, 7));
    assert!(rig.site.set_slot(a, 30) && rig.site.set_need(b, 128));
    rig.site.set_powered(sub, true);
    let saved = rig.site.save();
    let mut restored = RailSite::new(&rig.reg, RULES);
    restored.load(&saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert_eq!(restored.stations().collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(restored.substations().collect::<Vec<_>>(), vec![sub]);
    assert_eq!(
        (restored.view(a), restored.view(b)),
        (rig.site.view(a), rig.site.view(b))
    );
    let before = restored.save();
    assert!(restored.load(&[]).is_err() && restored.save() == before);
    let mut bad = saved;
    bad.push(0xFF);
    assert!(restored.load(&bad).is_err() && restored.save() == before);
}

#[test]
fn determinism_across_advance_cadence() {
    let build = || {
        let mut rig = Rig::new(origin());
        let (a, b) = (bp(1, 4, 2), bp(5, 4, 2));
        rig.put(a, "rail_station");
        rig.put(b, "rail_station");
        rig.put(bp(1, 4, 3), "rail_chute");
        rig.put(bp(5, 4, 3), "rail_tippler");
        rig.lay(2..=4, "rail_track");
        assert!(rig.site.set_line(a, 1) && rig.site.set_line(b, 1));
        let mut io = StubIo::default();
        let stock = vec![
            (Cargo::Item(RULES.locos[1]), 1),
            (Cargo::Item(RULES.wagons[0]), 1),
            (Cargo::Fluid(DIESEL), 4_000),
            (Cargo::Item(ORE), 64),
        ];
        io.stock.insert([a.x, a.y, a.z], stock);
        (rig.site, io)
    };
    let (mut fine, mut io_fine) = build();
    for _ in 0..80 {
        fine.advance(50, &mut io_fine);
    }
    let (mut coarse, mut io_coarse) = build();
    for _ in 0..4 {
        coarse.advance(1_000, &mut io_coarse);
    }
    let center = [coord(3), coord(4), coord(2)];
    assert_eq!(fine.save(), coarse.save());
    assert_eq!(fine.take_delivered(), coarse.take_delivered());
    assert_eq!(fine.marks(center, 16), coarse.marks(center, 16));
}

#[test]
fn wide_coord_roundtrip_matches_origin() {
    let off: i64 = 1_000_000;
    let (st, track, sub) = (
        bp(off + 1, 4, off + 2),
        bp(off + 2, 4, off + 2),
        bp(off + 3, 4, off + 2),
    );
    let mut rig = Rig::new(st.chunk());
    rig.put(st, "rail_station");
    rig.put(track, "rail_track");
    rig.put(sub, "rail_substation");
    assert!(rig.site.set_line(st, 3));
    let bytes = rig.site.save();
    let mut restored = RailSite::new(&rig.reg, RULES);
    restored.load(&bytes).unwrap();
    assert_eq!(restored.save(), bytes);
    assert_eq!(restored.stations().collect::<Vec<_>>(), vec![st]);
    assert_eq!(restored.substations().collect::<Vec<_>>(), vec![sub]);
    assert_eq!(restored.marks([st.x, st.y, st.z], 16), vec![]);
}
