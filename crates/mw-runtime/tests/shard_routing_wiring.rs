//! 运行时分片路由、跨分片两阶段消息、冲突拒收与 64 位 `Coord` 确定性接线测试。

use mw_runtime::sites::{Site, Sites};
use mw_runtime::{
    step_shards, BlockPos, BuildError, Builder, ChunkPos, CommandError, Coord, MemoryStore, Module,
    ModuleSet, Par, RawCmd, Receipt, RegionGrid, RegionId, Shard, SimPool, World, WorldConfig,
};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

const SYS_RELAY: &str = "base:shard_relay";
const FAR: Coord = 500_000_000_000;
const HIGH_BIT: Coord = 1i64 << 32;

#[derive(Clone, Debug, PartialEq, Eq)]
struct RelaySite(u64, u64);

impl Site for RelaySite {
    const ID: &'static str = SYS_RELAY;
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        let p: u64 = args.first().ok_or("period")?.parse().map_err(|_| "bad")?;
        (args.len() == 1 && p > 0)
            .then_some(Self(7, p))
            .ok_or("arg".into())
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let d: u64 = args.first().ok_or("d")?.parse().map_err(|_| "d")?;
        if op != "add" || args.len() != 1 {
            return Err("op".into());
        }
        self.0 = self.0.wrapping_add(d);
        Ok(self.0.to_le_bytes().to_vec())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.1)
    }
    fn advance(&mut self, from: u64, to: u64, seed: u64) -> bool {
        let mix = seed ^ to ^ from.rotate_left(9);
        self.0 = self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(mix);
        true
    }
    fn view(&self) -> u64 {
        self.0
    }
    fn encode(&self) -> Vec<u8> {
        [self.0.to_le_bytes(), self.1.to_le_bytes()].concat()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        let raw: [u8; 16] = b.try_into().map_err(|_| "len")?;
        let a = u64::from_le_bytes(raw[..8].try_into().unwrap());
        let p = u64::from_le_bytes(raw[8..].try_into().unwrap());
        (p > 0).then_some(Self(a, p)).ok_or("zero".into())
    }
}

struct RelayMod(Option<(RegionGrid, usize)>);
impl Module for RelayMod {
    fn id(&self) -> &'static str {
        "base:shard_relays"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut s = Sites::<RelaySite>::new(b.seed());
        if let Some((g, n)) = self.0 {
            s = s.sharded(g, n);
        }
        b.system(s)
    }
}

fn world(shard: Option<(RegionGrid, usize)>, threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(RelayMod(shard));
    set.build(WorldConfig {
        tick_ms: 50,
        threads,
        seed: 0x5A1D_6366,
    })
    .unwrap()
}

fn send(w: &mut World, op: u64, payload: &[u8]) -> Result<Receipt, CommandError> {
    let expected_revision = w.revision(SYS_RELAY).unwrap();
    let (target, payload) = (SYS_RELAY.into(), payload.to_vec());
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision,
        target,
        payload,
    })
}

const fn rg(x: Coord, z: Coord) -> RegionId {
    RegionId { x, z }
}

fn par_of(pool: &SimPool, threads: usize) -> Par<'_> {
    if threads > 1 {
        pool.par()
    } else {
        Par::serial()
    }
}

struct RouteShard(
    RegionId,
    Vec<(RegionId, u64)>,
    Vec<(u64, Vec<(RegionId, u64)>)>,
    usize,
);
impl Shard for RouteShard {
    type Msg = (RegionId, u64);
    fn compute(&mut self, now_ms: u64, out: &mut Vec<(RegionId, Self::Msg)>) {
        for (seq, &(to, tag)) in self.1.iter().enumerate() {
            out.push((to, (self.0, now_ms * 100 + tag * 10 + seq as u64)));
        }
    }
    fn apply(&mut self, now_ms: u64, inbox: Vec<Self::Msg>) {
        self.3 += 1;
        self.2.push((now_ms, inbox));
    }
}

struct CargoShard(i64, RegionId, RegionId);
impl Shard for CargoShard {
    type Msg = i64;
    fn compute(&mut self, now_ms: u64, out: &mut Vec<(RegionId, i64)>) {
        let send = (self.0 / 5 + (now_ms % 2) as i64).min(self.0);
        self.0 -= send;
        out.push((self.1, send));
        if self.0 > 0 {
            self.0 -= 1;
            out.push((self.2, 1));
        }
    }
    fn apply(&mut self, _: u64, inbox: Vec<i64>) {
        self.0 += inbox.into_iter().sum::<i64>();
    }
}

#[test]
fn region_grid_routes_columns_high_bits_and_border_adjacency() {
    assert_eq!(RegionGrid::new(0).shift(), 0);
    assert_eq!(RegionGrid::new(4).shift(), 4);
    assert_eq!(RegionGrid::new(99).shift(), 8);
    let g = RegionGrid::new(2);
    let (bx, bz) = (129, -65);
    let lo = g.of_block(BlockPos::new(bx, Coord::MIN, bz));
    let mid = g.of_block(BlockPos::new(bx, 0, bz));
    let hi = g.of_block(BlockPos::new(bx, Coord::MAX, bz));
    assert_eq!((lo, mid), (mid, hi));
    let shifted = g.of_block(BlockPos::new(bx + HIGH_BIT, 0, bz));
    assert_ne!(lo, shifted);
    let c = ChunkPos {
        x: (bx + HIGH_BIT).div_euclid(16),
        y: 3,
        z: bz.div_euclid(16),
    };
    assert_eq!(shifted, g.of_chunk(c));
    let far = g.of_block(BlockPos::new(FAR, 12, -FAR));
    assert!(!RegionGrid::adjacent(far, far));
    assert!(RegionGrid::adjacent(far, rg(far.x + 1, far.z)));
    assert!(RegionGrid::adjacent(far, rg(far.x - 1, far.z + 1)));
    assert!(!RegionGrid::adjacent(far, rg(far.x + 2, far.z)));
}

#[test]
fn two_phase_shard_routing_orders_inboxes_and_drops_missing_targets() {
    let (a, b, c, quiet) = (rg(-FAR, FAR), rg(0, 0), rg(FAR, FAR), rg(FAR, FAR + 1));
    let (miss1, miss2) = (rg(FAR + 9, -FAR), rg(Coord::MIN, Coord::MAX));
    let run = |threads: usize| {
        let pool = SimPool::new(threads).unwrap();
        let par = par_of(&pool, threads);
        let mut empty: BTreeMap<RegionId, RouteShard> = BTreeMap::new();
        assert_eq!(step_shards(&mut empty, 0, par), 0);
        let mut map = BTreeMap::from([
            (
                a,
                RouteShard(a, vec![(c, 1), (b, 2), (miss1, 3)], vec![], 0),
            ),
            (b, RouteShard(b, vec![(c, 4), (b, 5)], vec![], 0)),
            (c, RouteShard(c, vec![(b, 6), (miss2, 7)], vec![], 0)),
            (quiet, RouteShard(quiet, vec![], vec![], 0)),
        ]);
        let dropped = step_shards(&mut map, 50, par) + step_shards(&mut map, 100, par);
        let snap: Vec<_> = map.into_iter().map(|(k, s)| (k, s.3, s.2)).collect();
        (dropped, snap)
    };
    let (dropped, base) = run(1);
    assert_eq!(dropped, 4);
    assert_eq!(run(2), (dropped, base.clone()));
    assert_eq!(run(4), (dropped, base.clone()));
    for (id, applies, seen) in base {
        assert_eq!(applies, 2);
        for (_, inbox) in seen {
            assert!(inbox.windows(2).all(|w| w[0].0 <= w[1].0));
            if id == quiet {
                assert!(inbox.is_empty());
            } else if id == c {
                assert_eq!(
                    inbox.iter().map(|&(f, _)| f).collect::<Vec<_>>(),
                    vec![a, b]
                );
            }
        }
    }
}

#[test]
fn step_shards_conserves_cargo_deterministically_at_far_coords() {
    let nodes = [rg(-FAR, 0), rg(FAR - 1, 0), rg(FAR, 0), rg(FAR + 1, 0)];
    let ghost = rg(FAR + 99, 99);
    let run = |threads: usize| {
        let pool = SimPool::new(threads).unwrap();
        let par = par_of(&pool, threads);
        let mut map: BTreeMap<RegionId, CargoShard> = (0..nodes.len())
            .map(|i| (nodes[i], CargoShard(1000, nodes[(i + 1) % 4], ghost)))
            .collect();
        let drop_n: i64 = (0..16u64)
            .map(|s| step_shards(&mut map, s * 50, par) as i64)
            .sum();
        let stocks: Vec<i64> = map.values().map(|s| s.0).collect();
        assert_eq!(stocks.iter().sum::<i64>() + drop_n, 4000);
        (stocks, drop_n)
    };
    let base = run(1);
    assert!(base.1 > 0);
    assert_eq!(run(2), base);
    assert_eq!(run(4), base);
}

#[test]
fn sharded_world_rejects_bad_conflict_and_distinguishes_high_bit_coords() {
    let mut w = world(Some((RegionGrid::new(2), 1)), 2);
    let bad: [&[u8]; 6] = [
        &[0xFF, 0xFE],
        b"place 0 0",
        b"place bad 0 0 50",
        b"place 0 0 0 0",
        b"add 1 2 3 5",
        b"dismantle 1 2 3",
    ];
    let rej = |r| matches!(r, Err(CommandError::Rejected(_)));
    for (op, payload) in (1u64..).zip(bad) {
        assert!(rej(send(&mut w, op, payload)));
    }
    let rev = w.revision(SYS_RELAY).unwrap();
    let p_a = format!("place {FAR} 0 {} 100", -FAR);
    let mk = |payload: String| RawCmd {
        player: 1,
        op: 50,
        expected_revision: rev,
        target: SYS_RELAY.into(),
        payload: payload.into_bytes(),
    };
    let ok = mk(p_a.clone());
    assert_eq!(w.submit(ok.clone()).unwrap(), w.submit(ok).unwrap());
    let alt = mk(format!("place {FAR} 0 {} 200", -FAR));
    assert_eq!(w.submit(alt), Err(CommandError::Conflict));
    assert!(rej(send(&mut w, 51, p_a.as_bytes())));
    let hx = FAR + HIGH_BIT;
    assert!(send(&mut w, 52, format!("place {hx} 0 {} 100", -FAR).as_bytes()).is_ok());
    assert!(send(&mut w, 53, format!("add {hx} 0 {} 5", -FAR).as_bytes()).is_ok());
}

#[test]
fn sharded_world_matches_flat_across_threads_steps_and_save_restore() {
    let (lo, hi) = (FAR, FAR + HIGH_BIT);
    let spots = [
        (lo, 0, -lo, 50),
        (hi, 4, -lo, 75),
        (-lo, -2, lo, 100),
        (-65, 3, -1, 125),
    ];
    let run = |shard, step: u64, threads: usize| {
        let mut w = world(shard, threads);
        for (i, (x, y, z, p)) in spots.into_iter().enumerate() {
            let cmd = format!("place {x} {y} {z} {p}");
            send(&mut w, i as u64 + 1, cmd.as_bytes()).unwrap();
        }
        for _ in 0..(1000 / step) {
            w.advance(step).unwrap();
        }
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        (w.digest(), w.dropped_events(), store)
    };
    let base = run(None, 50, 1);
    for (step, th) in [(50, 1), (50, 2), (50, 4), (250, 4)] {
        assert_eq!(run(Some((RegionGrid::new(1), 1)), step, th), base);
    }
    let mut restored = world(Some((RegionGrid::new(1), 1)), 2);
    let (_, _, mut saved) = base;
    restored.load(&mut saved).unwrap();
    assert_eq!(restored.digest(), base.0);
}
