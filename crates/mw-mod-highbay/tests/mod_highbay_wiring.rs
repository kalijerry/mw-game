//! Integration tests for `mw-mod-highbay` wiring invariants.

use std::collections::BTreeMap;

use mw_mod_highbay::{
    DeskIo, HighBaySite, Stall, Stock, AISLE, CRANE_POWER, DESK_POWER, HEIGHT, MANIFEST, REACH,
};
use mw_world::{
    body::turned, BlockDef, BlockId, BlockPos, Chunk, Coord, LocalPos, Registry, StateKind, World,
    WorldEvent,
};

const DESK_NAME: &str = "warehouse_desk_t4";
const CRANE_NAME: &str = "stacker_crane_t4";
const RACK_NAME: &str = "high_rack_t4";
const ITEM_ORE: u32 = 101;
const ITEM_BOLT: u32 = 202;

struct Ids {
    desk: BlockId,
    crane: BlockId,
    rack: BlockId,
    other: BlockId,
}

fn setup() -> (Registry, Ids) {
    let mut reg = Registry::new();
    let d_name = format!("base:{DESK_NAME}");
    let c_name = format!("base:{CRANE_NAME}");
    let r_name = format!("base:{RACK_NAME}");
    let ids = Ids {
        desk: reg.register(BlockDef::solid(&d_name, 1)).unwrap(),
        crane: reg
            .register_stateful(BlockDef::solid(&c_name, 2), StateKind::Facing4)
            .unwrap(),
        rack: reg.register(BlockDef::solid(&r_name, 3)).unwrap(),
        other: reg.register(BlockDef::solid("base:stone", 4)).unwrap(),
    };
    (reg, ids)
}

fn cid(ids: &Ids, turn: u8) -> BlockId {
    BlockId(ids.crane.0 + u32::from(turn % 4))
}

fn put(pos: BlockPos, new: BlockId) -> WorldEvent {
    let old = BlockId(0);
    WorldEvent::BlockChanged { pos, old, new }
}

fn del(pos: BlockPos, old: BlockId) -> WorldEvent {
    let new = BlockId(0);
    WorldEvent::BlockChanged { pos, old, new }
}

fn off(o: BlockPos, dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(o.x + dx, o.y + dy, o.z + dz)
}

fn rack_at(c: BlockPos, turn: u8, along: i32, side: i32, up: i32) -> BlockPos {
    let [dx, dy, dz] = turned([side, up, along], turn);
    off(c, Coord::from(dx), Coord::from(dy), Coord::from(dz))
}

fn far_pos(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    let big = Coord::from(i32::MAX);
    BlockPos::new(big + dx, y, -(big + dz))
}

#[derive(Default)]
struct MemoryIo {
    in_q: BTreeMap<BlockPos, Vec<(u32, u64)>>,
    out: BTreeMap<BlockPos, Stock>,
    pulled: u64,
    pushed: u64,
}

impl DeskIo for MemoryIo {
    fn pull(&mut self, desk: BlockPos, mut room: u64) -> Vec<(u32, u64)> {
        let Some(q) = self.in_q.get_mut(&desk) else {
            return Vec::new();
        };
        let mut taken = Vec::new();
        for (item, left) in q.iter_mut() {
            let n = (*left).min(room);
            if n > 0 {
                *left -= n;
                room -= n;
                self.pulled += n;
                taken.push((*item, n));
            }
        }
        q.retain(|(_, n)| *n > 0);
        taken
    }

    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64 {
        if n > 0 {
            let stock = self.out.entry(desk).or_default();
            *stock.entry(item).or_default() += n;
            self.pushed += n;
        }
        n
    }
}

fn step_ms(site: &mut HighBaySite, io: &mut MemoryIo, ms: u64, n: usize) {
    for _ in 0..n {
        site.advance(ms, io);
    }
}

#[test]
fn manifest_and_constants_are_valid() {
    assert_eq!(MANIFEST.id, "highbay");
    assert_eq!(MANIFEST.namespaces, &["highbay"]);
    assert_eq!(MANIFEST.domains, &["workshop_highbay"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.version, MANIFEST.engine_min);
    const { assert!(REACH > 0 && AISLE > 0 && HEIGHT > 0) };
    const { assert!(DESK_POWER > 0 && CRANE_POWER > 0) };
}

#[test]
fn lifecycle_stall_power_and_item_conservation() {
    let (reg, ids) = setup();
    let world = World::new();
    let mut site = HighBaySite::new(&reg, DESK_NAME, CRANE_NAME, RACK_NAME);
    let desk = far_pos(1000, 64, 500);
    let crane = off(desk, 2, 0, 0);
    let rack = rack_at(crane, 0, 1, 1, 0);
    let miss = off(desk, 99, 0, 0);

    assert!(site.view(miss).is_none() && !site.set_order(miss, Some(ITEM_ORE)));
    assert!(site.apply(&world, &[put(desk, ids.desk)]).is_empty());
    assert_eq!(site.demands(), vec![(desk, DESK_POWER)]);
    assert_eq!(site.view(desk).unwrap().stall, Some(Stall::NoCrane));
    assert_eq!(site.cranes().count(), 0);

    site.apply(&world, &[put(crane, cid(&ids, 0))]);
    assert_eq!(site.demands(), vec![(desk, DESK_POWER + CRANE_POWER)]);
    assert_eq!(site.view(desk).unwrap().stall, Some(Stall::NoRack));
    let cv = site.cranes().next().unwrap();
    assert_eq!((cv.home, cv.turn), (crane, 0));

    site.apply(&world, &[put(rack, ids.rack)]);
    let v = site.view(desk).unwrap();
    assert_eq!((v.stall, v.cells, v.full), (None, 1, 0));

    let mut io = MemoryIo::default();
    io.in_q.insert(desk, vec![(ITEM_ORE, 100)]);
    site.set_power(desk, true);
    site.advance(50, &mut io);
    assert_eq!(io.pulled, 100);
    site.set_power(desk, false);
    site.advance(50, &mut io);
    assert_eq!(site.view(desk).unwrap().stall, Some(Stall::Power));

    site.set_power(desk, true);
    step_ms(&mut site, &mut io, 1000, 40);
    let v = site.view(desk).unwrap();
    assert_eq!(v.stall, None);
    assert_eq!(v.stored.get(&ITEM_ORE).copied(), Some(100));
    assert!(v.inbound.is_empty());

    assert!(site.set_order(desk, Some(ITEM_ORE)));
    step_ms(&mut site, &mut io, 1000, 40);
    let v = site.view(desk).unwrap();
    let held = v.crane.and_then(|c| c.load).map_or(0, |(_, n)| n);
    let sum: u64 = v.stored.values().chain(v.inbound.values()).sum();
    let out_sum: u64 = v.outbound.values().sum();
    assert_eq!(sum + out_sum + held + io.pushed, io.pulled);
    assert_eq!(io.pushed, 100);
}

#[test]
fn reach_aisle_boundaries_and_all_four_facings() {
    let (reg, ids) = setup();
    let world = World::new();
    let mut site = HighBaySite::new(&reg, DESK_NAME, CRANE_NAME, RACK_NAME);
    let desk = far_pos(2000, 10, 0);
    let far_out = off(desk, Coord::from(REACH) + 1, 0, 0);
    let edge = off(desk, Coord::from(REACH), 0, 0);
    site.apply(&world, &[put(desk, ids.desk), put(far_out, cid(&ids, 0))]);
    assert_eq!(site.view(desk).unwrap().stall, Some(Stall::NoCrane));
    site.apply(&world, &[put(edge, cid(&ids, 0))]);
    assert_eq!(site.cranes().next().unwrap().home, edge);

    for turn in 0..4u8 {
        let mut s = HighBaySite::new(&reg, DESK_NAME, CRANE_NAME, RACK_NAME);
        let d = far_pos(Coord::from(turn) * 1000, 20, 10);
        let c = off(d, 5, 0, 5);
        let evs = [
            put(d, ids.desk),
            put(c, cid(&ids, turn)),
            put(rack_at(c, turn, 1, 1, 0), ids.rack),
            put(rack_at(c, turn, AISLE, -1, HEIGHT - 1), ids.rack),
            put(rack_at(c, turn, 0, 1, 0), ids.rack),
            put(rack_at(c, turn, AISLE + 1, 1, 0), ids.rack),
            put(rack_at(c, turn, 1, 0, 0), ids.rack),
            put(rack_at(c, turn, 1, 2, 0), ids.rack),
            put(rack_at(c, turn, 1, 1, -1), ids.rack),
            put(rack_at(c, turn, 1, 1, HEIGHT), ids.rack),
        ];
        s.apply(&world, &evs);
        assert_eq!(s.view(d).unwrap().cells, 2, "turn {turn}");
    }
}

#[test]
fn chunk_events_and_teardown_preserve_or_drop_items() {
    let (reg, ids) = setup();
    let mut world = World::new();
    let (desk, crane) = (BlockPos::new(0, 0, 0), BlockPos::new(2, 0, 0));
    let rack = rack_at(crane, 0, 1, 1, 0);
    let mut chunk = Chunk::filled(BlockId(0));
    chunk.set(LocalPos::new(0, 0, 0), ids.desk);
    chunk.set(LocalPos::new(2, 0, 0), cid(&ids, 0));
    chunk.set(LocalPos::new(3, 0, 1), ids.rack);
    chunk.set(LocalPos::new(1, 0, 0), ids.other);
    let cpos = desk.chunk();
    world.insert_chunk(cpos, chunk);

    let mut site = HighBaySite::new(&reg, DESK_NAME, CRANE_NAME, RACK_NAME);
    let miss_c = BlockPos::new(500, 0, 500).chunk();
    let load = WorldEvent::ChunkLoaded(cpos);
    let unload = WorldEvent::ChunkUnloaded(cpos);
    let miss_ev = WorldEvent::ChunkLoaded(miss_c);
    assert!(site.apply(&world, &[miss_ev]).is_empty());
    assert!(site.apply(&world, &[load]).is_empty());
    assert_eq!(site.view(desk).unwrap().cells, 1);

    let mut io = MemoryIo::default();
    io.in_q.insert(desk, vec![(ITEM_BOLT, 40)]);
    site.set_power(desk, true);
    step_ms(&mut site, &mut io, 1000, 20);
    assert_eq!(site.view(desk).unwrap().stored.get(&ITEM_BOLT), Some(&40));

    assert!(site.apply(&world, &[unload]).is_empty());
    assert_eq!(site.view(desk).unwrap().stored.get(&ITEM_BOLT), Some(&40));

    assert!(site.apply(&world, &[del(crane, cid(&ids, 0))]).is_empty());
    assert_eq!(site.view(desk).unwrap().stall, Some(Stall::NoCrane));
    assert_eq!(site.view(desk).unwrap().stored.get(&ITEM_BOLT), Some(&40));

    let dropped = site.apply(&world, &[del(rack, ids.rack)]);
    assert_eq!(dropped, vec![(rack, Stock::from([(ITEM_BOLT, 40)]))]);

    io.in_q.insert(desk, vec![(ITEM_ORE, 12)]);
    site.advance(100, &mut io);
    let closed = site.apply(&world, &[del(desk, ids.desk)]);
    assert_eq!(closed, vec![(desk, Stock::from([(ITEM_ORE, 12)]))]);
    assert!(site.view(desk).is_none());
}

#[test]
fn save_load_roundtrip_corruption_and_determinism() {
    let (reg, ids) = setup();
    let world = World::new();
    let desk = far_pos(42, 32, 7);
    let crane = off(desk, 3, 0, 0);
    let rack = rack_at(crane, 2, 1, 1, 0);
    let init = [
        put(desk, ids.desk),
        put(crane, cid(&ids, 2)),
        put(rack, ids.rack),
    ];

    let run = |ms: u64, n: usize| {
        let mut s = HighBaySite::new(&reg, DESK_NAME, CRANE_NAME, RACK_NAME);
        s.apply(&world, &init);
        s.set_power(desk, true);
        let mut io = MemoryIo::default();
        io.in_q.insert(desk, vec![(ITEM_ORE, 80)]);
        step_ms(&mut s, &mut io, ms, n);
        s
    };

    let (coarse, fine) = (run(500, 10), run(50, 100));
    let bytes = coarse.save();
    assert_eq!(coarse.view(desk), fine.view(desk));
    assert_eq!(bytes, fine.save());

    let mut restored = HighBaySite::new(&reg, DESK_NAME, CRANE_NAME, RACK_NAME);
    restored.load(&bytes).unwrap();
    assert_eq!(restored.view(desk), coarse.view(desk));
    assert_eq!(restored.demands(), coarse.demands());
    assert_eq!(
        restored.cranes().collect::<Vec<_>>(),
        coarse.cranes().collect::<Vec<_>>()
    );

    let before = restored.save();
    let mut bad_ver = before.clone();
    bad_ver[0] = 99;
    for bad in [&[][..], &bad_ver[..], &before[..before.len() / 2]] {
        assert!(restored.load(bad).is_err());
        assert_eq!(restored.save(), before);
    }
}
