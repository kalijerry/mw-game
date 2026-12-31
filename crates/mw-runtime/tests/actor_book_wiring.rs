//! 运行时实体账本（`ActorBook`）生命周期、编解码、拒收语义、多线程与远坐标确定性接线测试。

use mw_runtime::actors_save::{
    decode_actor_names, encode_actor_names, load_from_store, save_to_store, ACTORS_DOMAIN,
    ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN,
};
use mw_runtime::{
    ActorBook, ActorDelta, ActorPose, ActorSpec, ChunkPos, Coord, Handle, MemoryStore, NameRemap,
    NameTable, Reader, Registry, RegistryBuilder, Residency, SimPool, StateStore, Writer,
    ACTOR_KIND,
};
use std::collections::{BTreeMap, BTreeSet};

const FAR_POS: [Coord; 3] = [50_000_000_123, -300_000_000_456, 90_000_000_789];
const FAR_NEG: [Coord; 3] = [-80_000_000_999, 12_000_000_001, -40_000_000_555];

fn spec(residency: Residency, speed_mm_s: i32) -> ActorSpec {
    ActorSpec {
        half_width_mm: 350,
        height_mm: 900,
        speed_mm_s,
        residency,
    }
}

fn pose(p: [Coord; 3]) -> ActorPose {
    ActorPose {
        pos_mm: p,
        vel_mm_s: [0, 0, 0],
        yaw_mdeg: 0,
    }
}

fn chunk_ids(book: &ActorBook, ch: ChunkPos) -> Vec<u64> {
    book.in_chunk(ch).iter().map(|r| r.id).collect()
}

fn reg_with(ids: &[&str]) -> Registry {
    let mut b = RegistryBuilder::default();
    b.kind(ACTOR_KIND);
    b.ids(ACTOR_KIND, ids.iter().map(|s| (*s).to_owned()))
        .unwrap();
    b.freeze().unwrap()
}

type RawRow = (u64, u32, [Coord; 3], u8, [i32; 3]);

fn push_rows(w: &mut Writer, rows: &[RawRow]) {
    w.u32(rows.len() as u32);
    for &(id, slot, pos, flag, rem) in rows {
        w.u64(id).u32(slot).coords(pos);
        w.i32(0).i32(0).i32(0).i32(0).u8(flag).u64(0);
        w.i32(rem[0]).i32(rem[1]).i32(rem[2]);
    }
}

fn raw_book(ver: u32, next_id: u64, active: &[RawRow], parked: &[RawRow]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(ver).u64(next_id);
    push_rows(&mut w, active);
    push_rows(&mut w, parked);
    w.finish()
}

fn dec_err(bytes: &[u8]) {
    assert!(ActorBook::decode_mapped(&mut Reader::new(bytes), None).is_err());
}

#[test]
fn spawn_remove_move_and_chunk_migration() {
    let mut book = ActorBook::new();
    assert!(book.is_empty() && book.parked_len() == 0);
    let keep = spec(Residency::Persistent, 800);
    let temp = spec(Residency::Ephemeral, 500);
    let a = book.spawn(Handle(0), keep, pose([-1, 0, 15_999]), 10);
    let b = book.spawn(Handle(1), temp, pose([16_000, 0, 0]), 20);
    let c0 = ChunkPos { x: -1, y: 0, z: 0 };
    let c1 = ChunkPos { x: 1, y: 0, z: 0 };
    let c2 = ChunkPos { x: 2, y: 0, z: -1 };
    assert_eq!(book.len(), 2);
    assert_eq!(book.active().map(|r| r.id).collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(
        (chunk_ids(&book, c0), chunk_ids(&book, c1)),
        (vec![a], vec![b])
    );

    assert_eq!(book.set_pose(a, pose([-1, 0, 15_999])), None);
    let dst = pose([32_000, 0, -1]);
    let mv = book.set_pose(a, dst);
    assert_eq!(mv, Some(ActorDelta::Moved { id: a, pose: dst }));
    assert!(chunk_ids(&book, c0).is_empty() && chunk_ids(&book, c2) == vec![a]);
    assert!(book.set_next_turn_ms(a, u64::MAX) && !book.set_next_turn_ms(999, 1));
    assert_eq!(book.get(a).unwrap().next_turn_ms, u64::MAX);

    assert_eq!(book.unload_chunk(c2), vec![ActorDelta::Removed { id: a }]);
    assert_eq!(book.parked_len(), 1);
    assert_eq!(book.parked().map(|r| r.id).collect::<Vec<_>>(), vec![a]);
    assert!(book.chunks().any(|ch| ch == c2) && book.unload_chunk(c2).is_empty());

    assert_eq!(book.unload_chunk(c1), vec![ActorDelta::Removed { id: b }]);
    assert!(book.parked_len() == 1 && book.get(b).is_none());

    let woke = book.load_chunk(c2);
    assert!(woke.len() == 1 && matches!(woke[0], ActorDelta::Spawned(r) if r.id == a));
    assert_eq!((book.len(), book.parked_len()), (1, 0));
    assert_eq!(book.remove(a).unwrap().id, a);
    assert!(book.remove(a).is_none() && chunk_ids(&book, c2).is_empty());
}

#[test]
fn store_roundtrip_and_name_remap() {
    let base_reg = reg_with(&["base:grazer", "base:runner"]);
    let mut store = MemoryStore::default();
    let (empty, empty_ms) = load_from_store(&mut store, &base_reg).unwrap();
    assert!(empty.is_empty() && empty_ms == 0);

    let specs = BTreeMap::from([
        (Handle(0), spec(Residency::Persistent, 1_333)),
        (Handle(1), spec(Residency::Persistent, 977)),
    ]);
    let mut book = ActorBook::new();
    let a = book.spawn(Handle(0), specs[&Handle(0)], pose([4_000, 0, 4_000]), 0);
    let b = book.spawn(Handle(1), specs[&Handle(1)], pose([24_000, 0, 4_000]), 0);
    book.step_passive(0, 350, 77, &specs);
    book.unload_chunk(ChunkPos { x: 1, y: 0, z: 0 });
    assert_eq!((book.len(), book.parked_len()), (1, 1));

    save_to_store(&mut store, &base_reg, &book, 350).unwrap();
    assert_eq!(load_from_store(&mut store, &base_reg).unwrap(), (book, 350));
    let tbl = base_reg.names(ACTOR_KIND).unwrap();
    assert_eq!(decode_actor_names(&encode_actor_names(tbl)).unwrap(), *tbl);

    let ext = reg_with(&["base:glider", "base:grazer", "base:runner"]);
    let (mut remapped, ms) = load_from_store(&mut store, &ext).unwrap();
    assert_eq!((ms, remapped.get(a).unwrap().kind), (350, Handle(1)));
    assert_eq!(remapped.parked_len(), 1);
    remapped.load_chunk(ChunkPos { x: 1, y: 0, z: 0 });
    assert_eq!(remapped.get(b).unwrap().kind, Handle(2));

    let dropped = reg_with(&["base:glider", "base:grazer"]);
    assert!(load_from_store(&mut store, &dropped).is_err());
}

#[test]
fn rejects_corrupted_duplicate_invalid_and_cross_dimension_bytes() {
    let r0: RawRow = (0, 0, [0; 3], 0, [0; 3]);
    dec_err(&raw_book(0, 1, &[], &[]));
    dec_err(&raw_book(99, 1, &[], &[]));
    dec_err(&raw_book(1, 2, &[r0, r0], &[]));
    dec_err(&raw_book(1, 2, &[r0], &[r0]));
    dec_err(&raw_book(1, 1, &[(1, 0, [0; 3], 0, [0; 3])], &[]));
    dec_err(&raw_book(1, 1, &[(0, 0, [0; 3], 2, [0; 3])], &[]));
    dec_err(&raw_book(1, 1, &[(0, 0, [0; 3], 0, [1_000, 0, 0])], &[]));
    dec_err(&raw_book(1, 1, &[(0, 0, [0; 3], 0, [-1, 0, 0])], &[]));
    let mut trail = raw_book(1, 1, &[], &[]);
    trail.push(0xaa);
    dec_err(&trail);
    dec_err(&trail[..4]);

    for bad in [
        Writer::new().u32(2).u32(0).finish(),
        Writer::new().u32(1).u32(99).finish(),
        Writer::new().u32(1).u32(0).u8(7).finish(),
    ] {
        assert!(decode_actor_names(&bad).is_err());
    }

    let surface = reg_with(&["base:surface_walker"]);
    let cinder = reg_with(&["base:cinder_strider"]);
    let mut store = MemoryStore::default();
    let mut s_book = ActorBook::new();
    let s_spec = spec(Residency::Persistent, 700);
    s_book.spawn(Handle(0), s_spec, pose([0; 3]), 0);
    save_to_store(&mut store, &surface, &s_book, 100).unwrap();
    // 跨维度加载：目标维度不含源维度的生物种类，必须拒收。
    assert!(load_from_store(&mut store, &cinder).is_err());

    let names = NameTable::from_names(vec!["base:surface_walker".into()]).unwrap();
    let remap = NameRemap::build(&BTreeMap::from([(ACTOR_KIND.into(), names)]), &cinder);
    let raw = store.read_state(ACTORS_DOMAIN).unwrap().unwrap();
    assert!(ActorBook::decode_mapped(&mut Reader::new(&raw), Some(&remap)).is_err());

    for bad_clk in [
        Writer::new().u32(9).u64(100).finish(),
        Writer::new().u32(1).u64(100).u8(1).finish(),
    ] {
        store.write_state(ACTOR_CLOCK_DOMAIN, &bad_clk).unwrap();
        assert!(load_from_store(&mut store, &surface).is_err());
    }
    let ok_clk = Writer::new().u32(1).u64(100).finish();
    let cinder_names = encode_actor_names(cinder.names(ACTOR_KIND).unwrap());
    store.write_state(ACTOR_CLOCK_DOMAIN, &ok_clk).unwrap();
    store
        .write_state(ACTOR_NAMES_DOMAIN, &cinder_names)
        .unwrap();
    assert!(load_from_store(&mut store, &surface).is_err());
}

#[test]
fn step_and_thread_count_determinism() {
    let kind = Handle(0);
    let specs = BTreeMap::from([(kind, spec(Residency::Persistent, 1_333))]);
    let mut base = ActorBook::new();
    for i in 0..272_i64 {
        let x = (i % 16) * 16_000 + (i * 37) % 1_000;
        let z = (i / 16) * 16_000 - (i * 53) % 1_000;
        base.spawn(kind, specs[&kind], pose([x, 0, z]), (i as u64 % 5) * 50);
    }
    let (mut seg, mut p2, mut p4) = (base.clone(), base.clone(), base.clone());
    let d1 = base.step_passive(0, 2_500, 9001, &specs);
    for i in 0..25_u64 {
        seg.step_passive(i * 100, 100, 9001, &specs);
    }
    let (pool2, pool4) = (SimPool::new(2).unwrap(), SimPool::new(4).unwrap());
    let d2 = p2.step_passive_with(0, 2_500, 9001, &specs, pool2.par());
    let d4 = p4.step_passive_with(0, 2_500, 9001, &specs, pool4.par());
    assert_eq!((&base, &base, &base), (&seg, &p2, &p4));
    assert_eq!((&d1, &d1), (&d2, &d4));

    let mut scoped = base.clone();
    let far = scoped.spawn(kind, specs[&kind], pose([9_000_000, 0, 9_000_000]), 0);
    let before = *scoped.get(far).unwrap();
    let only = BTreeSet::from([ChunkPos { x: 0, y: 0, z: 0 }]);
    scoped.step_passive_in(2_500, 1_000, 9001, &specs, Some(&only));
    assert_eq!(*scoped.get(far).unwrap(), before);
}

#[test]
fn far_coord_64bit_determinism_and_no_i32_truncation() {
    let kind = Handle(0);
    let reg = reg_with(&["base:far_walker"]);
    let specs = BTreeMap::from([(kind, spec(Residency::Persistent, 1_250))]);
    let mut single = ActorBook::new();
    let a = single.spawn(kind, specs[&kind], pose(FAR_POS), 0);
    let b = single.spawn(kind, specs[&kind], pose(FAR_NEG), 0);
    let c = single.spawn(
        kind,
        specs[&kind],
        pose([Coord::MAX - 500, 0, Coord::MIN + 500]),
        0,
    );
    let mut seg = single.clone();
    single.step_passive(0, 4_000, 2026, &specs);
    for i in 0..40_u64 {
        seg.step_passive(i * 100, 100, 2026, &specs);
    }
    assert_eq!(single, seg);

    for id in [a, b, c] {
        let p = single.get(id).unwrap().pose;
        let exp = ChunkPos {
            x: p.pos_mm[0].div_euclid(16_000),
            y: p.pos_mm[1].div_euclid(16_000),
            z: p.pos_mm[2].div_euclid(16_000),
        };
        assert_eq!(p.chunk(), exp);
        assert!(chunk_ids(&single, exp).contains(&id));
    }
    assert!(single.get(a).unwrap().pose.pos_mm[0] > Coord::from(i32::MAX));
    assert!(single.get(b).unwrap().pose.pos_mm[0] < Coord::from(i32::MIN));

    let far_ch = single.get(a).unwrap().pose.chunk();
    assert_eq!(single.unload_chunk(far_ch).len(), 1);
    let mut store = MemoryStore::default();
    save_to_store(&mut store, &reg, &single, 4_000).unwrap();
    let (mut restored, ms) = load_from_store(&mut store, &reg).unwrap();
    assert_eq!((restored.clone(), ms), (single, 4_000));
    restored.load_chunk(far_ch);
    assert_eq!(restored.get(a).unwrap().pose.pos_mm[1], FAR_POS[1]);
}
