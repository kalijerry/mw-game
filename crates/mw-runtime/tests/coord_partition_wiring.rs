//! 运行时分区、区块网格与 64 位 `Coord` 边界、异常拒收及步长无关确定性接线测试。

use mw_runtime::sites::{Site, Sites};
use mw_runtime::{
    coord, coord3, delta, delta3, from_i64, hash_bits, put, put3, shift, step_shards, take, take3,
    BlockPos, BlockStore, BuildError, Builder, ChunkPos, CommandError, Coord, MemoryStore, Module,
    ModuleSet, Par, RawCmd, Receipt, RegionGrid, RegionId, Shard, SimPool, World, WorldConfig,
};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

const SYS_NODE: &str = "base:grid_node";
const EDGE: Coord = 100_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
struct GridNode(u64, u64);

impl Site for GridNode {
    const ID: &'static str = SYS_NODE;
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        let [raw] = args else {
            return Err("period required".into());
        };
        let period: u64 = raw.parse().map_err(|_| "period")?;
        (period > 0).then_some(Self(1, period)).ok_or("zero".into())
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        if op != "bump" || args.len() != 1 {
            return Err("bad edit".into());
        }
        self.0 = self
            .0
            .wrapping_add(args[0].parse::<u64>().map_err(|_| "d")?);
        Ok(self.0.to_le_bytes().to_vec())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.1)
    }
    fn advance(&mut self, from: u64, to: u64, seed: u64) -> bool {
        let mix = seed ^ to ^ from.rotate_left(5);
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
        if b.len() != 16 {
            return Err("len".into());
        }
        let acc = u64::from_le_bytes(b[..8].try_into().map_err(|_| "a")?);
        let period = u64::from_le_bytes(b[8..].try_into().map_err(|_| "p")?);
        (period > 0)
            .then_some(Self(acc, period))
            .ok_or("zero".into())
    }
}

struct NodeMod(Option<(RegionGrid, usize)>);
impl Module for NodeMod {
    fn id(&self) -> &'static str {
        "base:grid_nodes"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut s = Sites::<GridNode>::new(b.seed());
        if let Some((g, n)) = self.0 {
            s = s.sharded(g, n);
        }
        b.system(s)
    }
}

fn world(shard: Option<(RegionGrid, usize)>, threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(NodeMod(shard));
    set.build(WorldConfig {
        tick_ms: 50,
        threads,
        seed: 0xC00D_6368,
    })
    .unwrap()
}

fn submit(w: &mut World, op: u64, payload: &[u8]) -> Result<Receipt, CommandError> {
    let expected_revision = w.revision(SYS_NODE).unwrap();
    let payload = payload.to_vec();
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision,
        target: SYS_NODE.into(),
        payload,
    })
}

fn ch(x: Coord, y: Coord, z: Coord) -> ChunkPos {
    ChunkPos { x, y, z }
}

fn rg(x: Coord, z: Coord) -> RegionId {
    RegionId { x, z }
}

#[test]
fn chunk_and_region_grid_cover_quadrants_shift_clamp_and_extremes() {
    assert_eq!(RegionGrid::new(0).shift(), 0);
    assert_eq!(RegionGrid::default().shift(), RegionGrid::DEFAULT_SHIFT);
    assert_eq!(RegionGrid::new(8).shift(), 8);
    assert_eq!(RegionGrid::new(u32::MAX).shift(), 8);

    let g = RegionGrid::new(2);
    for (p, c, r) in [
        (BlockPos::new(0, 0, 0), ch(0, 0, 0), rg(0, 0)),
        (BlockPos::new(63, 15, 63), ch(3, 0, 3), rg(0, 0)),
        (BlockPos::new(-1, -1, -1), ch(-1, -1, -1), rg(-1, -1)),
        (BlockPos::new(-64, 16, 64), ch(-4, 1, 4), rg(-1, 1)),
        (BlockPos::new(64, -17, -65), ch(4, -2, -5), rg(1, -2)),
    ] {
        assert_eq!(p.chunk(), c);
        assert_eq!(g.of_chunk(c), r);
        assert_eq!(g.of_block(p), r);
    }
    let lo = BlockPos::new(-129, Coord::MIN, 255);
    let hi = BlockPos::new(-129, Coord::MAX, 255);
    assert_eq!(g.of_block(lo), g.of_block(hi));

    let far = BlockPos::new(EDGE, 0, -EDGE);
    let fr = g.of_block(far);
    assert_eq!(fr, g.of_chunk(far.chunk()));
    let min_r = g.of_block(BlockPos::new(Coord::MIN, 0, Coord::MIN));
    let max_r = g.of_block(BlockPos::new(Coord::MAX, 0, Coord::MAX));
    assert!(min_r.x < 0 && min_r.z < 0 && max_r.x > 0 && max_r.z > 0);
    assert!(!RegionGrid::adjacent(fr, fr));
    assert!(RegionGrid::adjacent(fr, rg(fr.x + 1, fr.z - 1)));
    assert!(!RegionGrid::adjacent(fr, rg(fr.x + 2, fr.z)));
}

#[test]
fn coord_helpers_protect_overflow_and_preserve_high_bits() {
    assert_eq!(coord(i32::MIN), i32::MIN as Coord);
    assert_eq!(coord3([-1, 0, 1]), [-1, 0, 1]);
    assert_eq!(from_i64(EDGE), Some(EDGE));
    let s = shift([EDGE, -5, -EDGE], [12, 5, -3]);
    assert_eq!(s, [EDGE + 12, 0, -EDGE - 3]);
    assert_eq!(delta(Coord::MAX, Coord::MIN), i32::MAX);
    assert_eq!(delta(Coord::MIN, Coord::MAX), i32::MIN);
    let d3 = delta3([Coord::MAX, 10, Coord::MIN], [Coord::MIN, 3, Coord::MAX]);
    assert_eq!(d3, [i32::MAX, 7, i32::MIN]);
    assert_ne!(hash_bits(42), hash_bits(42 + (1i64 << 32)));

    let sample = [EDGE + 7, -9_000_000_000, Coord::MIN + 19];
    let mut buf = Vec::new();
    put(&mut buf, sample[0]);
    put3(&mut buf, sample);
    let mut slice = buf.as_slice();
    assert_eq!(take(&mut slice).unwrap(), sample[0]);
    assert_eq!(take3(&mut slice).unwrap(), sample);
    assert!(slice.is_empty());
    let (mut s1, mut s2) = (&buf[..3], &buf[..10]);
    assert!(take(&mut s1).is_err() && take3(&mut s2).is_err());
}

#[test]
fn block_store_buckets_enforce_idempotent_parking_and_sorted_order() {
    let mut store = BlockStore::<u64>::default();
    let p_neg = BlockPos::new(-17, -1, -33);
    let p_pos = BlockPos::new(EDGE, 64, -EDGE);
    let p_mid = BlockPos::new(0, 0, 0);
    assert_eq!(store.insert(p_pos, 3), None);
    assert_eq!(store.insert(p_neg, 1), None);
    assert_eq!(store.insert(p_mid, 2), None);
    assert_eq!(store.insert(p_mid, 20), Some(2));

    let miss = ch(99, 0, 99);
    assert!(!store.park(miss) && !store.resume(miss));
    assert!(store.park(p_neg.chunk()) && !store.park(p_neg.chunk()));
    assert_eq!(store.insert(p_neg, 10), Some(1));
    assert_eq!(store.get(p_neg), Some(&10));
    let active: Vec<_> = store.active().map(|(p, &v)| (p, v)).collect();
    assert_eq!(active, vec![(p_mid, 20), (p_pos, 3)]);
    let keys: Vec<_> = store.buckets().map(|(c, p, _)| (c, p)).collect();
    let expect = vec![
        (p_neg.chunk(), true),
        (p_mid.chunk(), false),
        (p_pos.chunk(), false),
    ];
    assert_eq!(keys, expect);
    assert!(store.resume(p_neg.chunk()) && !store.resume(p_neg.chunk()));
    assert_eq!(store.remove(p_neg), Some(10));
    assert_eq!(store.remove(p_neg), None);
    assert_eq!(store.buckets().count(), 2);
}

#[test]
fn sites_reject_invalid_duplicate_and_conflicting_coord_commands() {
    let mut w = world(Some((RegionGrid::default(), 1)), 1);
    let bad: [&[u8]; 6] = [
        &[0xFF, 0xFE],
        b"place 1 2",
        b"place nope 0 0 50",
        b"place 0 0 0 0",
        b"dismantle 5 6 7",
        b"bump 5 6 7 3",
    ];
    for (op, payload) in (1u64..).zip(bad) {
        let r = submit(&mut w, op, payload);
        assert!(matches!(r, Err(CommandError::Rejected(_))), "op={op}");
    }
    let far = format!("place {EDGE} -4 {} 100", -EDGE);
    let expected_revision = w.revision(SYS_NODE).unwrap();
    let mk = |payload: Vec<u8>| RawCmd {
        player: 1,
        op: 100,
        expected_revision,
        target: SYS_NODE.into(),
        payload,
    };
    let ok = mk(far.as_bytes().to_vec());
    assert_eq!(w.submit(ok.clone()).unwrap(), w.submit(ok).unwrap());
    let alt = mk(format!("place {EDGE} -4 {} 150", -EDGE).into_bytes());
    assert_eq!(w.submit(alt), Err(CommandError::Conflict));
    let dup = submit(&mut w, 101, far.as_bytes());
    assert!(matches!(dup, Err(CommandError::Rejected(_))));
    let rm = format!("dismantle {EDGE} -4 {}", -EDGE);
    assert!(submit(&mut w, 102, rm.as_bytes()).is_ok());
    let rm2 = submit(&mut w, 103, rm.as_bytes());
    assert!(matches!(rm2, Err(CommandError::Rejected(_))));
}

struct RingShard {
    id: Coord,
    value: i64,
}
impl Shard for RingShard {
    type Msg = i64;
    fn compute(&mut self, now_ms: u64, out: &mut Vec<(RegionId, i64)>) {
        let send = (self.value / 4) + (now_ms % 3) as i64;
        self.value -= send;
        out.push((rg(self.id + 1, 0), send));
    }
    fn apply(&mut self, _: u64, inbox: Vec<i64>) {
        self.value += inbox.into_iter().sum::<i64>();
    }
}

#[test]
fn step_size_and_pool_threads_keep_partition_state_deterministic() {
    let spots = [
        (EDGE, 0, -EDGE, 50),
        (-EDGE, 12, EDGE, 100),
        (-65, -3, -1, 75),
        (64, 7, 129, 125),
    ];
    let run = |shard, step: u64, threads: usize| {
        let mut w = world(shard, threads);
        for (i, (x, y, z, p)) in spots.into_iter().enumerate() {
            let cmd = format!("place {x} {y} {z} {p}");
            submit(&mut w, i as u64 + 1, cmd.as_bytes()).unwrap();
        }
        for _ in 0..(1000 / step) {
            w.advance(step).unwrap();
        }
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        (w.digest(), store)
    };
    let base = run(None, 50, 1);
    for (step, th) in [(100, 1), (250, 1), (1000, 1), (50, 2), (250, 4)] {
        assert_eq!(run(Some((RegionGrid::new(2), 1)), step, th), base);
    }
    let mut restored = world(Some((RegionGrid::new(2), 1)), 2);
    let (_, mut saved) = base;
    restored.load(&mut saved).unwrap();
    assert_eq!(restored.digest(), base.0);

    let run_shards = |threads: usize| -> (Vec<i64>, usize) {
        let pool = SimPool::new(threads).unwrap();
        let par = if threads > 1 {
            pool.par()
        } else {
            Par::serial()
        };
        let ids = [EDGE - 1, EDGE, EDGE + 1];
        let mut map: BTreeMap<RegionId, RingShard> = ids
            .into_iter()
            .map(|id| (rg(id, 0), RingShard { id, value: 100 }))
            .collect();
        let drop_n: usize = (0..12).map(|t| step_shards(&mut map, t * 50, par)).sum();
        (map.into_values().map(|s| s.value).collect(), drop_n)
    };
    let base_s = run_shards(1);
    assert_eq!(base_s.1, 12);
    assert_eq!(run_shards(2), base_s);
    assert_eq!(run_shards(4), base_s);
}
