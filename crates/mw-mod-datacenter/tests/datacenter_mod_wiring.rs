//! 数据中心模组接线集成测试：走廊与光纤通道联动、存档编解码与非法载荷拒收、
//! 批量步长无关确定性，以及 64 位 `Coord` 远坐标隔离。

use std::collections::{BTreeMap, BTreeSet};

use mw_mod_datacenter::{
    DataSite, Halls, Model, AIR_CROWDED_SIDES, CABLE_REACH, CROWDED_SIDES, FIBER_REACH, MANIFEST,
    SCHED_WEIGHT, SLOT_RACKS, SWITCH_PORTS, UNITS_PER_ACCEL, UNITS_PER_LINKED, UNITS_PER_RACK,
    UNITS_PER_SCHED,
};
use mw_world::{
    put_pos, BlockDef, BlockId, BlockPos, Coord, Registry, WorldEvent, AIR, HORIZONTAL_LIMIT,
};

const HALL: BlockPos = BlockPos::new(0, 0, 0);
const FAR_A: BlockPos = BlockPos::new(50_000_000_000, 12, -75_000_000_000);
const FAR_B: BlockPos = BlockPos::new(-80_000_000_000, 4, 60_000_000_000);
const SW: usize = 0;
const RACK: usize = 1;
const EXTRA: usize = 2;
const OPT: usize = 3;
const SCHED: usize = 4;
const ACCEL: usize = 5;
const AIR_R: usize = 6;

struct Fixture(Registry, [BlockId; 7]);

impl Fixture {
    fn new() -> Self {
        let mut r = Registry::new();
        let names = [
            "base:switch",
            "base:rack",
            "base:extra_rack",
            "base:optical",
            "base:sched",
            "base:accel",
            "base:air_rack",
        ];
        let ids = names.map(|n| r.register(BlockDef::solid(n, 0)).unwrap());
        Self(r, ids)
    }

    fn site(&self) -> DataSite {
        DataSite::new(&self.0, "switch", "rack", "optical")
            .also_rack(&self.0, "extra_rack")
            .also_model(&self.0, "sched", Model::Sched)
            .also_model(&self.0, "accel", Model::Accel)
            .also_model(&self.0, "air_rack", Model::Air)
    }
}

#[derive(Default)]
struct MockHalls(
    BTreeMap<BlockPos, BlockPos>,
    BTreeSet<BlockPos>,
    BTreeSet<BlockPos>,
);

impl MockHalls {
    fn assign(&mut self, hall: BlockPos, ps: &[BlockPos]) {
        self.0.extend(ps.iter().map(|&p| (p, hall)));
    }
}

impl Halls for MockHalls {
    fn hall_of(&self, p: BlockPos) -> Option<BlockPos> {
        self.0.get(&p).copied()
    }
    fn running(&self, p: BlockPos) -> bool {
        !self.1.contains(&p)
    }
    fn starved(&self, p: BlockPos) -> bool {
        self.2.contains(&p)
    }
}

fn at(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn put(pos: BlockPos, new: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged { pos, old: AIR, new }
}

fn del(pos: BlockPos, old: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged { pos, old, new: AIR }
}

fn push_set(out: &mut Vec<u8>, ps: &[BlockPos]) {
    out.extend((ps.len() as u32).to_le_bytes());
    ps.iter().for_each(|&p| put_pos(out, p));
}

fn enc_v4(sw: &[BlockPos], rk: &[BlockPos], op: &[BlockPos], md: &[(BlockPos, u8)]) -> Vec<u8> {
    let mut out = vec![4];
    [sw, rk, op].iter().for_each(|l| push_set(&mut out, l));
    out.extend((md.len() as u32).to_le_bytes());
    md.iter().for_each(|&(p, c)| {
        put_pos(&mut out, p);
        out.push(c);
    });
    out
}

#[test]
fn manifest_and_block_replacement_wiring() {
    assert_eq!(MANIFEST.id, "datacenter");
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["datacenter"]);
    assert_eq!(MANIFEST.domains, &["workshop_datacenter"]);
    let f = Fixture::new();
    let mut site = f.site();
    let (sw, r1, r2) = (at(0, 0, 0), at(2, 0, 0), at(4, 0, 0));
    site.apply(&[put(sw, f.1[SW]), put(r1, f.1[SCHED]), put(r2, f.1[EXTRA])]);
    assert!(site.is_switch(sw) && !site.is_switch(r1));
    let mut h = MockHalls::default();
    h.assign(HALL, &[sw, r1, r2]);
    let b = site.tallies(&h)[&HALL];
    let want_u = UNITS_PER_SCHED + UNITS_PER_RACK;
    assert_eq!((b.racks, b.sched, b.units), (2, 1, want_u));
    assert_eq!(b.slots, (SCHED_WEIGHT + 1) / SLOT_RACKS);
    // 替换为普通机柜时必须清除旧型号；拆除交换机柜后 sources 为空。
    site.apply(&[put(r1, f.1[RACK])]);
    let r = site.tallies(&h)[&HALL];
    assert_eq!((r.racks, r.sched, r.units), (2, 0, UNITS_PER_RACK * 2));
    site.apply(&[del(sw, f.1[SW])]);
    assert!(!site.is_switch(sw) && site.sources(&h).is_empty());
}

#[test]
fn aisle_throttling_and_fiber_channel_combined_wiring() {
    assert_eq!((CROWDED_SIDES, AIR_CROWDED_SIDES), (3, 2));
    let f = Fixture::new();
    let mut site = f.site();
    let (sw1, sw2, opt) = (at(0, 0, 0), at(0, 0, 1), at(2, 0, 0));
    let (n1, n2, n3) = (at(2, 0, 1), at(2, 0, -1), at(3, 0, 0));
    let (stopped, unformed) = (at(6, 0, 0), at(20, 0, 20));
    let ev = [
        put(sw1, f.1[SW]),
        put(sw2, f.1[SW]),
        put(opt, f.1[OPT]),
        put(n1, f.1[RACK]),
        put(n2, f.1[RACK]),
        put(n3, f.1[RACK]),
        put(stopped, f.1[ACCEL]),
        put(unformed, f.1[OPT]),
    ];
    site.apply(&ev);
    let mut h = MockHalls::default();
    h.assign(HALL, &[sw1, sw2, opt, n1, n2, n3, stopped]);
    h.1.insert(stopped);
    let t = site.tallies(&h)[&HALL];
    assert_eq!((t.racks, t.optical, t.linked, t.accel), (5, 1, 1, 1));
    assert_eq!((t.running, t.throttled), (4, 1));
    assert_eq!(t.units, (UNITS_PER_LINKED >> 1) + UNITS_PER_RACK * 3);
    assert_eq!(t.slots, (2 + 3) / SLOT_RACKS);
    let srcs = site.sources(&h);
    assert_eq!(srcs.len(), 2);
    assert!(srcs.iter().all(|s| s.group == HALL && s.tally == t));
    h.2.insert(HALL);
    let s = site.tallies(&h)[&HALL];
    assert_eq!((s.units, s.slots), (t.units / 2, t.slots / 2));
}

#[test]
fn relay_fiber_past_cable_reach_and_multi_switch_ports() {
    let f = Fixture::new();
    let mut site = f.site();
    let (sw1, sw2) = (at(0, 0, 0), at(0, 1, 0));
    let n = SWITCH_PORTS + 2;
    let chain: Vec<BlockPos> = (1..=n)
        .map(|i| at(i as Coord * FIBER_REACH as Coord, 0, 0))
        .collect();
    let mut ev = vec![put(sw1, f.1[SW]), put(sw2, f.1[SW])];
    ev.extend(chain.iter().map(|&p| put(p, f.1[OPT])));
    site.apply(&ev);
    let mut h = MockHalls::default();
    h.assign(HALL, &[sw1, sw2]);
    h.assign(HALL, &chain);
    let t = site.tallies(&h)[&HALL];
    let over = chain
        .iter()
        .filter(|p| p.x.abs_diff(sw1.x) > CABLE_REACH)
        .count() as u32;
    assert_eq!((t.linked as usize, t.throttled), (n, over));
    assert!(over > 0);
    let want = (n as u32 - over) * UNITS_PER_LINKED + over * (UNITS_PER_LINKED >> 1);
    assert_eq!(t.units, want);
}

#[test]
fn save_load_roundtrip_legacy_versions_and_reject_corrupt() {
    let f = Fixture::new();
    let mut site = f.site();
    let (sw, r0, rs) = (at(0, 0, 0), at(2, 0, 0), at(4, 0, 0));
    let (ra, rr, ro) = (at(6, 0, 0), at(8, 0, 0), at(0, 0, 2));
    site.apply(&[
        put(sw, f.1[SW]),
        put(r0, f.1[RACK]),
        put(rs, f.1[SCHED]),
        put(ra, f.1[ACCEL]),
        put(rr, f.1[AIR_R]),
        put(ro, f.1[OPT]),
    ]);
    let bytes = site.save();
    let mut back = f.site();
    back.load(&bytes).unwrap();
    assert_eq!(back.save(), bytes);
    let mut h = MockHalls::default();
    h.assign(HALL, &[sw, r0, rs, ra, rr, ro]);
    let t = back.tallies(&h)[&HALL];
    assert_eq!((t.racks, t.optical, t.linked), (5, 1, 1));
    assert_eq!((t.sched, t.accel, t.air), (1, 1, 1));
    let want = UNITS_PER_RACK * 2 + UNITS_PER_SCHED + UNITS_PER_ACCEL + UNITS_PER_LINKED;
    assert_eq!(t.units, want);
    let (mut v2, mut v3) = (vec![2], vec![3]);
    [&[sw][..], &[r0], &[ro]]
        .iter()
        .for_each(|l| push_set(&mut v2, l));
    [&[sw][..], &[rs], &[ro], &[rs]]
        .iter()
        .for_each(|l| push_set(&mut v3, l));
    let (mut l2, mut l3) = (f.site(), f.site());
    l2.load(&v2).unwrap();
    l3.load(&v3).unwrap();
    assert_eq!(
        (l2.tallies(&h)[&HALL].sched, l3.tallies(&h)[&HALL].sched),
        (0, 1)
    );
    let (mut trailing, mut bad_ver) = (bytes.clone(), bytes.clone());
    trailing.push(0xAA);
    bad_ver[0] = 5;
    let mut bad = vec![
        vec![],
        vec![0],
        vec![1],
        vec![255],
        bad_ver,
        trailing,
        enc_v4(&[sw, sw], &[], &[], &[]),
        enc_v4(&[sw], &[rs], &[], &[(rs, 0), (rs, 1)]),
        enc_v4(&[sw], &[rs], &[], &[(rs, 3)]),
    ];
    bad.extend([1, 4, bytes.len() / 2, bytes.len() - 1].map(|n| bytes[..n].to_vec()));
    for payload in bad {
        assert!(back.load(&payload).is_err());
        assert_eq!(back.save(), bytes);
    }
}

#[test]
fn step_size_determinism_and_far_coord_64bit_isolation() {
    let f = Fixture::new();
    let (sw, r1, r2, r3) = (at(0, 0, 0), at(2, 0, 0), at(4, 0, 0), at(0, 0, 2));
    let ev = [
        put(sw, f.1[SW]),
        put(r1, f.1[RACK]),
        put(r2, f.1[SCHED]),
        put(r3, f.1[OPT]),
        put(r1, f.1[ACCEL]),
        del(r2, f.1[SCHED]),
        put(r2, f.1[AIR_R]),
    ];
    let mut h = MockHalls::default();
    h.assign(HALL, &[sw, r1, r2, r3]);
    let run = |step: usize| {
        let mut s = f.site();
        ev.chunks(step).for_each(|c| s.apply(c));
        (s.save(), s.tallies(&h), s.sources(&h))
    };
    let expected = run(ev.len());
    for step in [1, 2, 3, 5] {
        assert_eq!(run(step), expected);
    }
    assert!(FAR_A.x.abs() < HORIZONTAL_LIMIT && FAR_B.z.abs() < HORIZONTAL_LIMIT);
    let oa = at(FAR_A.x + FIBER_REACH as Coord, FAR_A.y, FAR_A.z);
    let ob = at(FAR_B.x + FIBER_REACH as Coord + 1, FAR_B.y, FAR_B.z);
    let mut far = f.site();
    far.apply(&[
        put(FAR_A, f.1[SW]),
        put(oa, f.1[OPT]),
        put(FAR_B, f.1[SW]),
        put(ob, f.1[OPT]),
    ]);
    let mut back = f.site();
    back.load(&far.save()).unwrap();
    let mut fh = MockHalls::default();
    fh.assign(FAR_A, &[FAR_A, oa]);
    fh.assign(FAR_B, &[FAR_B, ob]);
    let ts = back.tallies(&fh);
    assert_eq!((ts[&FAR_A].linked, ts[&FAR_A].units), (1, UNITS_PER_LINKED));
    assert_eq!((ts[&FAR_B].linked, ts[&FAR_B].units), (0, UNITS_PER_RACK));
    assert_eq!(back.sources(&fh).len(), 2);
}
