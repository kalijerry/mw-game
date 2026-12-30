//! 运行时区域/区块存储隔离、多区域并发确定性、损坏/版本/越界键拒收与远坐标 64 位 `Coord` 接线测试。

use mw_runtime::{
    put3, step_shards, take3, BlockPos, BlockStore, BuildError, Builder, ChunkPos, Context, Coord,
    MemoryStore, Module, ModuleSet, Par, RawCmd, Reader, RegionGrid, RegionId, SaveError, Shard,
    SimPool, StateStore, System, Wake, World, WorldConfig, Writer,
};
use std::collections::BTreeMap;

const SYS_ID: &str = "base:region_store";
const SYS_VER: u32 = 2;
const FAR_POS: Coord = 1_200_000_000_777;
const FAR_NEG: Coord = -3_400_000_000_555;

struct RegionSys {
    ver: u32,
    grid: RegionGrid,
    entries: BTreeMap<BlockPos, u64>,
}

fn enc_pos(pos: BlockPos) -> Vec<u8> {
    let mut b = Vec::with_capacity(24);
    put3(&mut b, pos.to_array());
    b
}
fn dec_pos(mut raw: &[u8]) -> Result<BlockPos, String> {
    let arr = take3(&mut raw).map_err(|e| format!("{e:?}"))?;
    raw.is_empty()
        .then_some(BlockPos::from_array(arr))
        .ok_or_else(|| "len".into())
}

impl System for RegionSys {
    type Snapshot = Vec<(BlockPos, u64)>;
    fn name(&self) -> &'static str {
        SYS_ID
    }
    fn version(&self) -> u32 {
        self.ver
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.entries.iter().map(|(&p, &v)| (p, v)).collect()
    }
    fn command(&mut self, _: u64, p: &[u8]) -> Result<Vec<u8>, String> {
        let mut r = Reader::new(p);
        let (pos, val) = (dec_pos(r.bytes()?)?, r.u64()?);
        r.is_empty().then_some(()).ok_or("trailing cmd")?;
        if val == 0 {
            self.entries.remove(&pos);
        } else {
            self.entries.insert(pos, val);
        }
        Ok(vec![])
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.grid.shift()).u32(self.entries.len() as u32);
        for (&p, &v) in &self.entries {
            let rid = self.grid.of_block(p);
            w.u64(rid.x as u64)
                .u64(rid.z as u64)
                .bytes(&enc_pos(p))
                .u64(v);
        }
        w.finish()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let shift = r.u32()?;
        if shift > 8 {
            return Err("region shift oob".into());
        }
        let mut next = Self {
            ver: self.ver,
            grid: RegionGrid::new(shift),
            entries: BTreeMap::new(),
        };
        for _ in 0..r.u32()? {
            let rid = RegionId {
                x: r.u64()? as Coord,
                z: r.u64()? as Coord,
            };
            let (pos, val) = (dec_pos(r.bytes()?)?, r.u64()?);
            if next.grid.of_block(pos) != rid || next.entries.insert(pos, val).is_some() {
                return Err("block outside region or dup".into());
            }
        }
        r.is_empty()
            .then_some(next)
            .ok_or_else(|| "trailing".into())
    }
}

impl RegionSys {
    fn new(ver: u32) -> Self {
        Self {
            ver,
            grid: RegionGrid::default(),
            entries: BTreeMap::new(),
        }
    }
}
struct RegionMod(u32);
impl Module for RegionMod {
    fn id(&self) -> &'static str {
        "base:region_mod"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(RegionSys::new(self.0))
    }
}
fn world_ver(ver: u32) -> World {
    let mut s = ModuleSet::new();
    s.add(RegionMod(ver));
    s.build(WorldConfig::default()).unwrap()
}
fn new_world() -> World {
    world_ver(SYS_VER)
}

fn put_block(w: &mut World, pos: BlockPos, val: u64) {
    let rev = w.revision(SYS_ID).unwrap();
    let payload = Writer::new().bytes(&enc_pos(pos)).u64(val).finish();
    let cmd = RawCmd {
        player: 1,
        op: rev + 1,
        expected_revision: rev,
        target: SYS_ID.into(),
        payload,
    };
    w.submit(cmd).unwrap();
}

#[derive(Clone, Debug)]
struct RegionShard(RegionId, BlockStore<u64>, Vec<RegionId>);
impl Shard for RegionShard {
    type Msg = (RegionId, u64);
    fn compute(&mut self, now_ms: u64, out: &mut Vec<(RegionId, Self::Msg)>) {
        let p = BlockPos::new(self.0.x * 64, 0, self.0.z * 64);
        let next = self.1.get(p).copied().unwrap_or(0) + now_ms;
        self.1.insert(p, next);
        out.extend(self.2.iter().map(|&peer| (peer, (self.0, next % 97 + 1))));
    }
    fn apply(&mut self, now_ms: u64, inbox: Vec<Self::Msg>) {
        let p = BlockPos::new(self.0.x * 64 + 1, 0, self.0.z * 64);
        for (src, d) in inbox {
            let cur = self.1.get(p).copied().unwrap_or(0);
            self.1
                .insert(p, cur.wrapping_mul(31) ^ d ^ (src.x as u64) ^ now_ms);
        }
    }
}

#[test]
fn region_and_chunk_buckets_isolate_and_park_independently() {
    let mut st: BlockStore<u64> = BlockStore::default();
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(16, 0, 0));
    let (neg, far) = (
        BlockPos::new(-1, -17, -1),
        BlockPos::new(FAR_POS, 42, FAR_NEG),
    );
    for (p, v) in [(a, 10), (b, 20), (neg, 30), (far, 40)] {
        assert_eq!(st.insert(p, v), None);
    }
    assert!(st.park(a.chunk()) && !st.park(a.chunk()));
    let active: Vec<_> = st.active().map(|(p, &v)| (p, v)).collect();
    assert_eq!(active, vec![(neg, 30), (b, 20), (far, 40)]);
    *st.get_mut(a).unwrap() = 11;
    assert_eq!(st.insert(a, 12), Some(11));
    assert!(st.active().all(|(p, _)| p != a) && st.resume(a.chunk()));
    assert_eq!(st.remove(b), Some(20));
    let bk: Vec<_> = st.buckets().map(|(c, pk, e)| (c, pk, e.len())).collect();
    assert!(bk.len() == 3 && bk.iter().all(|&(_, pk, n)| !pk && n == 1));
    assert!(bk.windows(2).all(|w| w[0].0 < w[1].0));
}

#[test]
fn multi_region_parallel_shards_match_serial() {
    let r = |x, z| RegionId { x, z };
    let ids = [r(-2, -1), r(0, 0), r(1, 2), r(10_000_000, -10_000_000)];
    let missing = r(99, 99);
    let run = |par: Par<'_>| {
        let mut shards = BTreeMap::new();
        for (i, &id) in ids.iter().enumerate() {
            let peers = vec![ids[(i + 1) % ids.len()], missing];
            shards.insert(id, RegionShard(id, BlockStore::default(), peers));
        }
        let dropped: usize = (1..=6u64)
            .map(|s| step_shards(&mut shards, s * 50, par))
            .sum();
        let dump: Vec<_> = shards
            .iter()
            .map(|(&id, s)| (id, s.1.active().map(|(p, &v)| (p, v)).collect::<Vec<_>>()))
            .collect();
        (dropped, dump)
    };
    let expected = run(Par::serial());
    assert_eq!(expected.0, ids.len() * 6);
    for workers in [1, 2, 4, 8] {
        assert_eq!(run(SimPool::new(workers).unwrap().par()), expected);
    }
}

#[test]
fn rejects_corrupted_version_mismatched_and_oob_region_keys() {
    let (p1, p2) = (BlockPos::new(2, 0, 2), BlockPos::new(128, 0, -128));
    let mut ms = MemoryStore::default();
    let mut hi_w = world_ver(SYS_VER + 1);
    put_block(&mut hi_w, p1, 77);
    hi_w.save(&mut ms).unwrap();
    let e_hi = new_world().load(&mut ms);
    assert!(matches!(e_hi, Err(SaveError::FutureVersion { .. })));
    let mut lo_w = world_ver(SYS_VER - 1);
    put_block(&mut lo_w, p1, 77);
    let mut lo_ms = MemoryStore::default();
    lo_w.save(&mut lo_ms).unwrap();
    let e_lo = new_world().load(&mut lo_ms);
    assert!(matches!(e_lo, Err(SaveError::Migration { .. })));
    let mut w = new_world();
    put_block(&mut w, p1, 77);
    put_block(&mut w, p2, 88);
    let mut ok = MemoryStore::default();
    w.save(&mut ok).unwrap();
    let dom = ok.read_state("base-region_store").unwrap().unwrap();
    let mut bad_dom = ok.clone();
    bad_dom
        .write_state("base-region_store", &dom[..dom.len() - 1])
        .unwrap();
    let e_dom = new_world().load(&mut bad_dom);
    assert!(matches!(e_dom, Err(SaveError::Restore { .. })));
    let mut bad = ok;
    bad.write_state("runtime-meta", &[0xFF, 0x00]).unwrap();
    let e_meta = new_world().load(&mut bad);
    assert!(matches!(e_meta, Err(SaveError::Format(_))));
    w.save(&mut bad).unwrap();
    let q = bad.read_state("runtime-meta_corrupt").unwrap();
    assert_eq!(q, Some(vec![0xFF, 0x00]));
    let sys = RegionSys::new(SYS_VER);
    let mut oob = Writer::new();
    oob.u32(2).u32(1).u64(0).u64(0).bytes(&enc_pos(p2)).u64(1);
    assert!(sys.restore(SYS_VER, &oob.finish()).is_err());
    let mut sh = Writer::new();
    sh.u32(9).u32(0);
    assert!(sys.restore(SYS_VER, &sh.finish()).is_err());
}

#[test]
fn far_coord_64bit_region_mapping_and_persistence_are_deterministic() {
    let grid = RegionGrid::new(2);
    assert_eq!(RegionGrid::new(12).shift(), 8);
    let list = [
        BlockPos::new(FAR_POS, 10, FAR_NEG),
        BlockPos::new(FAR_NEG, -5, FAR_POS),
        BlockPos::new(-1, 0, -1),
        BlockPos::new(0, 0, 0),
    ];
    let mut w = new_world();
    for (i, &pos) in list.iter().enumerate() {
        let ch = pos.chunk();
        let nb = ChunkPos {
            x: ch.x + 4,
            y: ch.y,
            z: ch.z,
        };
        assert_eq!(grid.of_block(pos), grid.of_chunk(ch));
        assert!(!RegionGrid::adjacent(
            grid.of_block(pos),
            grid.of_block(pos)
        ));
        assert!(RegionGrid::adjacent(grid.of_chunk(ch), grid.of_chunk(nb)));
        put_block(&mut w, pos, (i as u64 + 1) * 100);
    }
    let (digest, mut st) = (w.digest(), MemoryStore::default());
    w.save(&mut st).unwrap();
    let mut loaded = new_world();
    loaded.load(&mut st).unwrap();
    assert_eq!(loaded.digest(), digest);
    let snap = loaded
        .snapshot_of::<Vec<(BlockPos, u64)>>(SYS_ID)
        .unwrap()
        .1;
    assert_eq!(snap.len(), list.len());
    for (i, &pos) in list.iter().enumerate() {
        assert!(snap.contains(&(pos, (i as u64 + 1) * 100)));
    }
}
