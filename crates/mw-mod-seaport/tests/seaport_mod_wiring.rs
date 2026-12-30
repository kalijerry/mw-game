//! 港口模组接线扩展测试：清单、岸桥归属、吊箱/航次/满场、编解码拒收、步长确定性与远坐标隔离。
use mw_mod_seaport::{
    Berth, DockIo, DockStall, SeaportSite, BERTH_OUT, CRANE_POWER, DESK_POWER, MANIFEST, MAX_ROUTE,
    REACH,
};
use mw_runtime::{from_i64, put, put3, Coord};
use mw_world::{
    coord, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent,
    CHUNK_SIZE,
};
use std::collections::BTreeMap;
const A: BlockPos = BlockPos::new(4, 8, 4);
const B: BlockPos = BlockPos::new(164, 8, 4);
type Yard = BTreeMap<BlockPos, BTreeMap<u32, u64>>;
#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct Docks(Yard, Yard, u64);

impl Docks {
    fn put_in(&mut self, desk: BlockPos, item: u32, n: u64) {
        *self.0.entry(desk).or_default().entry(item).or_default() += n;
    }
    fn get(m: &Yard, d: BlockPos, item: u32) -> u64 {
        m.get(&d).and_then(|s| s.get(&item)).copied().unwrap_or(0)
    }
}

impl DockIo for Docks {
    fn pull(&mut self, desk: BlockPos, mut left: u64) -> Vec<(u32, u64)> {
        let mut out = Vec::new();
        for (&item, have) in self.0.entry(desk).or_default() {
            let n = left.min(*have);
            left -= n;
            *have -= n;
            if n > 0 {
                out.push((item, n));
            }
        }
        out
    }
    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64 {
        let have = self.1.entry(desk).or_default().entry(item).or_default();
        let put = n.min(self.2.saturating_sub(*have));
        *have += put;
        put
    }
}

struct Harbour(World, SeaportSite, Docks, Registry);

impl Harbour {
    fn new() -> Self {
        let mut reg = Registry::new();
        for name in ["base:desk", "base:crane", "base:water", "base:stone"] {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
        let site = SeaportSite::new(&reg, "desk", "crane");
        let docks = Docks(Yard::new(), Yard::new(), 100_000);
        Self(World::new(), site, docks, reg)
    }
    fn span(&mut self, origin: Coord) {
        let w = origin.div_euclid(coord(CHUNK_SIZE)) - 1;
        let e = (origin + coord(180)).div_euclid(coord(CHUNK_SIZE)) + 2;
        for x in w..=e {
            for z in -1..4 {
                for y in -1..2 {
                    let p = ChunkPos { x, y, z };
                    if self.0.chunk(p).is_none() {
                        self.0.insert_chunk(p, Chunk::default());
                    }
                }
            }
        }
    }
    fn set(&mut self, pos: BlockPos, name: &str) {
        self.0.set_block(pos, self.3.lookup(name).unwrap());
    }
    fn sync(&mut self) {
        let ev = self.0.drain_events();
        self.1.apply(&self.0, &ev);
    }
    fn desk_crane(&mut self, desk: BlockPos) -> BlockPos {
        let c = desk.offset([6, 0, 0]);
        self.set(desk, "base:desk");
        self.set(c, "base:crane");
        self.set(c.offset([0, -3, BERTH_OUT]), "base:water");
        c
    }
    fn pair() -> (Self, BlockPos) {
        let mut h = Self::new();
        h.span(coord(0));
        let ca = h.desk_crane(A);
        h.desk_crane(B);
        h.sync();
        for d in [A, B] {
            assert!(h.1.set_route(d, 7));
            h.1.set_power(d, true);
        }
        (h, ca)
    }
    fn run(&mut self, mut left: u64, step: u64) {
        while left > 0 {
            let dt = left.min(step);
            self.1.advance(dt, &mut self.2);
            left -= dt;
        }
    }
}

fn hdr(desks: &[(BlockPos, u16, u8)], cranes: &[(BlockPos, u8, u8, Coord)]) -> Vec<u8> {
    let mut o = vec![1u8];
    o.extend((desks.len() as u32).to_le_bytes());
    for &(p, r, pw) in desks {
        put3(&mut o, [p.x, p.y, p.z]);
        o.extend(r.to_le_bytes());
        o.push(pw);
    }
    o.extend((cranes.len() as u32).to_le_bytes());
    for &(p, t, w, wy) in cranes {
        put3(&mut o, [p.x, p.y, p.z]);
        o.extend([t, w]);
        put(&mut o, wy);
    }
    o
}

#[test]
fn manifest_and_crane_reach_tie_breaking() {
    assert_eq!(MANIFEST.id, "seaport");
    assert_eq!(MANIFEST.namespaces, &["seaport"]);
    assert_eq!(MANIFEST.domains, &["workshop_seaport"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let mut h = Harbour::new();
    h.span(coord(0));
    let (d1, d2) = (BlockPos::new(4, 8, 4), BlockPos::new(64, 8, 4));
    h.set(d1, "base:desk");
    h.set(d2, "base:desk");
    for (x, want) in [
        (34, (1, 0)),
        (64 + coord(REACH) + 1, (1, 0)),
        (64 + coord(REACH), (1, 1)),
    ] {
        let p = BlockPos::new(x, 8, 4);
        h.set(p, "base:crane");
        h.set(p.offset([0, -3, BERTH_OUT]), "base:water");
        h.sync();
        let got = (h.1.view(d1).unwrap().cranes, h.1.view(d2).unwrap().cranes);
        assert_eq!(got, want);
    }
}

#[test]
fn lifting_voyages_and_yard_full_follow_dock_state() {
    let (mut h, ca) = Harbour::pair();
    assert_eq!((h.1.lifting(A), h.1.lifting(ca)), (None, Some(false)));
    h.1.set_power(A, false);
    h.2.put_in(A, 3, 64);
    h.run(1_000, 50);
    assert_eq!(h.1.lifting(ca), Some(false));
    h.1.set_power(A, true);
    h.run(500, 50);
    assert_eq!((h.1.lifting(ca), h.1.voyages().count()), (Some(true), 1));
    for d in [A, B] {
        for dx in [10, 14, 18] {
            let c = d.offset([dx, 0, 0]);
            h.set(c, "base:crane");
            h.set(c.offset([0, -3, BERTH_OUT]), "base:water");
        }
    }
    h.sync();
    h.2 .2 = 0;
    h.2.put_in(A, 2, 20_000);
    for _ in 0..1_200 {
        h.1.advance(1_000, &mut h.2);
        if h.1.view(B).unwrap().stall == Some(DockStall::YardFull) {
            break;
        }
    }
    assert_eq!(h.1.view(B).unwrap().stall, Some(DockStall::YardFull));
    assert_eq!(Docks::get(&h.2 .1, B, 2), 0);
}

#[test]
fn rerouting_chunk_events_and_berth_directions() {
    let mut h = Harbour::new();
    h.span(coord(0));
    let _ = h.0.drain_events();
    let ca = h.desk_crane(A);
    h.desk_crane(B);
    let _ = h.0.drain_events();
    let ev = [A, B, ca].map(|p| WorldEvent::ChunkLoaded(p.chunk()));
    h.1.apply(&h.0, &ev);
    assert_eq!(h.1.route(A), Some(0));
    assert_eq!(h.1.route(A.offset([0, 1, 0])), None);
    let berth = h.1.berth(A).unwrap();
    assert_eq!((berth.heading(), berth.seaward()), ([1, 0], [0, 1]));
    h.1.apply(&h.0, &[WorldEvent::ChunkUnloaded(A.chunk())]);
    assert!(h.1.set_route(A, 7) && h.1.set_route(B, 7));
    h.1.set_power(A, true);
    h.1.set_power(B, true);
    h.2.put_in(A, 4, 128);
    h.run(15_000, 50);
    assert!(h.1.set_route(A, 0));
    let (va, vb) = (h.1.view(A).unwrap(), h.1.view(B).unwrap());
    let q = |m: &BTreeMap<u32, u64>| m.get(&4).copied().unwrap_or(0);
    assert_eq!((va.partner, vb.partner), (None, None));
    let kept = q(&va.outbound) + q(&va.inbound) + q(&vb.outbound) + q(&vb.inbound);
    assert_eq!(kept + Docks::get(&h.2 .0, A, 4), 128);
}

#[test]
fn save_load_rejects_corrupt_truncated_and_illegal_payloads() {
    let empty = SeaportSite::new(&Harbour::new().3, "desk", "crane").save();
    let mut back = SeaportSite::new(&Harbour::new().3, "desk", "crane");
    back.load(&empty).unwrap();
    assert_eq!(back.save(), empty);
    let (mut h, _) = Harbour::pair();
    h.2.put_in(A, 3, 120);
    h.run(12_000, 50);
    let bytes = h.1.save();
    let mut target = SeaportSite::new(&h.3, "desk", "crane");
    target.load(&bytes).unwrap();
    let guard = target.save();
    let mut bad = vec![vec![], vec![0], vec![2]];
    bad.extend([1, 5, 10, bytes.len() / 2, bytes.len() - 1].map(|c| bytes[..c].to_vec()));
    bad.push([bytes.as_slice(), &[0xAA]].concat());
    let tail = &empty[9..];
    for c in [
        hdr(&[(A, MAX_ROUTE + 1, 0)], &[]),
        hdr(&[(A, 1, 2)], &[]),
        hdr(&[], &[(A, 4, 0, 0)]),
        hdr(&[], &[(A, 0, 2, 0)]),
        hdr(&[(A, 1, 1)], &[]),
    ] {
        bad.push([c.as_slice(), tail].concat());
    }
    for p in bad {
        assert!(target.load(&p).is_err());
        assert_eq!(target.save(), guard, "坏档不动原态");
    }
}

#[test]
fn step_size_determinism_matches_state_and_cargo() {
    let run = |steps: &[u64]| {
        let (mut h, _) = Harbour::pair();
        h.2.put_in(A, 3, 100);
        h.2.put_in(B, 5, 120);
        let (mut t, mut i) = (0u64, 0usize);
        while t < 50_000 {
            let dt = steps[i % steps.len()].min(50_000 - t);
            h.1.advance(dt, &mut h.2);
            t += dt;
            i += 1;
        }
        let v: Vec<_> = h.1.voyages().collect();
        (h.1.save(), h.2, h.1.view(A), h.1.view(B), v)
    };
    let base = run(&[50]);
    for s in [&[250][..], &[1_000][..], &[50, 150, 1_000, 300, 500][..]] {
        assert_eq!(run(s), base);
    }
}

#[test]
fn far_coord_route_pairs_stay_isolated() {
    let mut h = Harbour::new();
    let bases: Vec<_> = [-99_900_000_000, 99_900_000_000]
        .into_iter()
        .filter_map(from_i64)
        .collect();
    let mut desks = Vec::new();
    for (o, route, item, qty) in [(bases[0], 11, 5, 80), (bases[1], 22, 9, 96)] {
        h.span(o);
        let l = BlockPos::new(o + A.x, A.y, A.z);
        let r = BlockPos::new(o + B.x, B.y, B.z);
        h.desk_crane(l);
        h.desk_crane(r);
        desks.push((l, r, route, item, qty));
    }
    h.sync();
    for &(l, r, route, item, qty) in &desks {
        assert!(h.1.set_route(l, route) && h.1.set_route(r, route));
        h.1.set_power(l, true);
        h.1.set_power(r, true);
        h.2.put_in(l, item, qty);
    }
    let dm = h.1.demands();
    assert!(dm.len() == 4 && dm.iter().all(|&(_, p)| p == DESK_POWER + CRANE_POWER));
    h.run(47_000, 250);
    let mut back = SeaportSite::new(&h.3, "desk", "crane");
    back.load(&h.1.save()).unwrap();
    for &(l, r, _, item, qty) in &desks {
        let at = [l.x + coord(6), 5, l.z + coord(BERTH_OUT)];
        assert_eq!(Docks::get(&h.2 .1, r, item), qty);
        assert_eq!(back.berth(l), Some(Berth { at, turn: 0 }));
        assert_eq!(back.view(l).unwrap().partner, Some(r));
    }
}
