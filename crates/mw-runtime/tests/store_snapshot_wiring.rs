//! 运行时存档快照往返、损坏/未来版本拒收、`MemoryStore` 一致性及远坐标确定性接线测试。

use mw_runtime::actors_save::{
    decode_actor_names, load_from_store, save_to_store, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN,
    ACTOR_NAMES_DOMAIN,
};
use mw_runtime::{
    read_saved_packs, ActorBook, ActorPose, ActorSpec, BuildError, Builder, Context, Coord,
    MemoryStore, Module, ModuleSet, RawCmd, Reader, Registry, RegistryBuilder, Residency,
    SaveError, StateStore, System, Wake, World, WorldConfig, Writer, ACTOR_KIND,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const SYS_ID: &str = "base:snap_wire";
const DOMAIN_KEY: &str = "base-snap_wire";
const META_DOMAIN: &str = "runtime-meta";
const QUARANTINE_DOMAIN: &str = "runtime-meta_corrupt";
const FAR_COORD: Coord = 100_000_000_000;
const FAR_MM: Coord = 1_200_000_000_000;

type SnapData = (u64, BTreeMap<[Coord; 3], u64>);
fn encode_snap((acc, map): &SnapData) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(*acc).u32(map.len() as u32);
    for (&pos, &val) in map {
        w.coords(pos).u64(val);
    }
    w.finish()
}
fn decode_snap(bytes: &[u8]) -> Result<SnapData, String> {
    let mut r = Reader::new(bytes);
    let (acc, count, mut map) = (r.u64()?, r.u32()? as usize, BTreeMap::new());
    for _ in 0..count {
        if map.insert(r.coords()?, r.u64()?).is_some() {
            return Err("dup".into());
        }
    }
    r.is_empty().then_some((acc, map)).ok_or("tail".into())
}
struct SnapSys(u32, SnapData);
impl System for SnapSys {
    type Snapshot = Arc<SnapData>;
    fn name(&self) -> &'static str {
        SYS_ID
    }
    fn version(&self) -> u32 {
        self.0
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let s = ctx.now_ms().rotate_left(7) ^ self.1 .1.len() as u64;
        self.1 .0 = self
            .1
             .0
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(s);
        ctx.changed();
        Wake::At(ctx.now_ms() + 50)
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let mut r = Reader::new(payload);
        let (pos, val) = (r.coords()?, r.u64()?);
        if !r.is_empty() {
            return Err("参数多余".into());
        }
        self.1 .1.insert(pos, val);
        self.1 .0 = self.1 .0.wrapping_add(val);
        Ok(self.1 .0.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> Self::Snapshot {
        Arc::new(self.1.clone())
    }
    fn save(&self) -> Vec<u8> {
        encode_snap(&self.1)
    }
    fn restore(&self, ver: u32, bytes: &[u8]) -> Result<Self, String> {
        if ver != self.0 {
            return Err("版本不匹配".into());
        }
        Ok(Self(self.0, decode_snap(bytes)?))
    }
}
struct SnapMod(u32);
impl Module for SnapMod {
    fn id(&self) -> &'static str {
        SYS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(SnapSys(self.0, SnapData::default()))
    }
}
fn build_world(ver: u32, threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(SnapMod(ver));
    set.build(WorldConfig {
        tick_ms: 50,
        threads,
        seed: 0x5A17_6374,
    })
    .unwrap()
}
fn submit_put(world: &mut World, op: u64, pos: [Coord; 3], val: u64) {
    let mut w = Writer::new();
    w.coords(pos).u64(val);
    let (expected_revision, payload) = (world.revision(SYS_ID).unwrap(), w.finish());
    let target = SYS_ID.into();
    world
        .submit(RawCmd {
            player: 1,
            op,
            expected_revision,
            target,
            payload,
        })
        .unwrap();
}
fn sample_points() -> [([Coord; 3], u64); 3] {
    [
        ([FAR_COORD, -4, -FAR_COORD], 11),
        ([-FAR_COORD - 17, 12, FAR_COORD + 9], 29),
        ([Coord::MIN / 2, 0, Coord::MAX / 2], 43),
    ]
}
fn actor_reg(names: &[&str]) -> Registry {
    let mut rb = RegistryBuilder::default();
    rb.kind(ACTOR_KIND);
    rb.ids(ACTOR_KIND, names.iter().map(|&s| s.to_owned()))
        .unwrap();
    rb.freeze().unwrap()
}
fn patch_meta(base: &MemoryStore, f: impl FnOnce(&mut Vec<u8>)) -> MemoryStore {
    let mut s = base.clone();
    let mut raw = s.read_state(META_DOMAIN).unwrap().unwrap();
    f(&mut raw);
    s.write_state(META_DOMAIN, &raw).unwrap();
    s
}

#[test]
fn memory_store_roundtrip_and_snapshot_isolation() {
    let mut world = build_world(1, 1);
    for (i, (pos, val)) in sample_points().into_iter().enumerate() {
        submit_put(&mut world, i as u64 + 1, pos, val);
    }
    world.advance(250).unwrap();
    let (digest, ms, rev) = (
        world.digest(),
        world.now_ms(),
        world.revision(SYS_ID).unwrap(),
    );
    let held = Arc::clone(world.snapshot_of::<Arc<SnapData>>(SYS_ID).unwrap().1);
    let mut store = MemoryStore::default();
    world.save(&mut store).unwrap();
    assert!(store.read_state(META_DOMAIN).unwrap().is_some());
    assert!(store.read_state(DOMAIN_KEY).unwrap().is_some());
    world.advance(150).unwrap();
    assert_ne!(world.digest(), digest);
    let mut restored = build_world(1, 1);
    restored.load(&mut store).unwrap();
    assert_eq!((restored.digest(), restored.now_ms()), (digest, ms));
    assert_eq!(restored.revision(SYS_ID), Some(rev));
    let view = restored.snapshot_of::<Arc<SnapData>>(SYS_ID).unwrap().1;
    assert_eq!(**view, *held);
    assert!(!Arc::ptr_eq(view, &held));
    let mut store2 = MemoryStore::default();
    restored.save(&mut store2).unwrap();
    assert_eq!(store2, store);
}

#[test]
fn corrupted_and_future_version_bytes_are_rejected_without_clobbering() {
    let mut world = build_world(1, 1);
    submit_put(&mut world, 1, [FAR_COORD, 0, -FAR_COORD], 7);
    world.advance(100).unwrap();
    let mut valid = MemoryStore::default();
    world.save(&mut valid).unwrap();
    world.advance(100).unwrap();
    let before = world.digest();
    for mut bad in [
        patch_meta(&valid, |r| r.truncate(3)),
        patch_meta(&valid, |r| r[..4].copy_from_slice(&0u32.to_le_bytes())),
        patch_meta(&valid, |r| r.push(0xAA)),
    ] {
        assert!(matches!(world.load(&mut bad), Err(SaveError::Format(_))));
        assert_eq!(world.digest(), before);
    }
    let mut future = patch_meta(&valid, |r| r[..4].copy_from_slice(&99u32.to_le_bytes()));
    let err = world.load(&mut future);
    assert!(matches!(
        err,
        Err(SaveError::FutureVersion { domain, found: 99, .. }) if domain == META_DOMAIN
    ));
    assert!(matches!(
        read_saved_packs(&mut future),
        Err(SaveError::FutureVersion { found: 99, .. })
    ));
    let mut bad_dom = valid.clone();
    let mut dom = bad_dom.read_state(DOMAIN_KEY).unwrap().unwrap();
    *dom.last_mut().unwrap() ^= 0xFF;
    bad_dom.write_state(DOMAIN_KEY, &dom).unwrap();
    assert!(
        matches!(world.load(&mut bad_dom), Err(SaveError::Restore { domain, .. }) if domain == SYS_ID)
    );
    let (v2, mut v2_store) = (build_world(2, 1), MemoryStore::default());
    v2.save(&mut v2_store).unwrap();
    assert!(
        matches!(world.load(&mut v2_store), Err(SaveError::FutureVersion { domain, found: 2, current: 1 }) if domain == SYS_ID)
    );
    assert_eq!(world.digest(), before);
    let bad_bytes = vec![1u8, 2, 3];
    valid.write_state(META_DOMAIN, &bad_bytes).unwrap();
    world.save(&mut valid).unwrap();
    assert_eq!(
        valid.read_state(QUARANTINE_DOMAIN).unwrap(),
        Some(bad_bytes)
    );
}

#[test]
fn actors_save_roundtrip_far_coords_remap_and_reject_corruption() {
    let mut empty = MemoryStore::default();
    let reg_a = actor_reg(&["base:scout", "base:hauler"]);
    let (eb, ems) = load_from_store(&mut empty, &reg_a).unwrap();
    assert!(eb.is_empty() && eb.parked_len() == 0 && ems == 0);
    let scout = reg_a.handle(ACTOR_KIND, "base:scout").unwrap();
    let hauler = reg_a.handle(ACTOR_KIND, "base:hauler").unwrap();
    let spec = ActorSpec {
        half_width_mm: 400,
        height_mm: 1_800,
        speed_mm_s: 1_200,
        residency: Residency::Persistent,
    };
    let mut book = ActorBook::new();
    let p_a = ActorPose {
        pos_mm: [FAR_MM, -1_500, -FAR_MM],
        vel_mm_s: [250, 0, -100],
        yaw_mdeg: 90_000,
    };
    let p_p = ActorPose {
        pos_mm: [-(FAR_MM + 32_000), 2_000, FAR_MM + 64_000],
        vel_mm_s: [0; 3],
        yaw_mdeg: 180_000,
    };
    book.spawn(scout, spec, p_a, 500);
    book.spawn(hauler, spec, p_p, 750);
    book.unload_chunk(p_p.chunk());
    let mut store = MemoryStore::default();
    save_to_store(&mut store, &reg_a, &book, 4_250).unwrap();
    let reg_b = actor_reg(&["base:anchor", "base:hauler", "base:scout"]);
    let (loaded, sim_ms) = load_from_store(&mut store, &reg_b).unwrap();
    assert_eq!((sim_ms, loaded.len(), loaded.parked_len()), (4_250, 1, 1));
    let (a, p) = (
        loaded.active().next().unwrap(),
        loaded.parked().next().unwrap(),
    );
    assert_eq!(
        (a.kind, a.pose),
        (reg_b.handle(ACTOR_KIND, "base:scout").unwrap(), p_a)
    );
    assert_eq!(
        (p.kind, p.pose),
        (reg_b.handle(ACTOR_KIND, "base:hauler").unwrap(), p_p)
    );
    let names = store.read_state(ACTOR_NAMES_DOMAIN).unwrap().unwrap();
    let (mut bad_n, mut ext_n) = (names.clone(), names);
    bad_n[..4].copy_from_slice(&2u32.to_le_bytes());
    ext_n.push(0);
    assert!(decode_actor_names(&bad_n).is_err() && decode_actor_names(&ext_n).is_err());
    let mut bad_clk = store.clone();
    let mut clk = bad_clk.read_state(ACTOR_CLOCK_DOMAIN).unwrap().unwrap();
    clk.push(1);
    bad_clk.write_state(ACTOR_CLOCK_DOMAIN, &clk).unwrap();
    assert!(load_from_store(&mut bad_clk, &reg_b).is_err());
    store.write_state(ACTORS_DOMAIN, &[0xFF, 0x00]).unwrap();
    assert!(load_from_store(&mut store, &reg_b).is_err());
}

#[test]
fn step_size_and_threads_keep_snapshot_and_store_deterministic() {
    let run = |step: u64, threads: usize| {
        let mut world = build_world(1, threads);
        for (i, (pos, val)) in sample_points().into_iter().enumerate() {
            submit_put(&mut world, i as u64 + 1, pos, val);
        }
        for _ in 0..(1_000 / step) {
            world.advance(step).unwrap();
        }
        let mut store = MemoryStore::default();
        world.save(&mut store).unwrap();
        (world.digest(), store)
    };
    let base = run(50, 1);
    for (step, threads) in [(100, 1), (250, 1), (1_000, 1), (50, 2), (250, 2)] {
        assert_eq!(run(step, threads), base);
    }
    let (mut restored, (digest, mut saved)) = (build_world(1, 2), base);
    restored.load(&mut saved).unwrap();
    assert_eq!(restored.digest(), digest);
}
