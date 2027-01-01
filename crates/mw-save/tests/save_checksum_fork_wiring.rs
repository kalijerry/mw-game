//! `mw-save` 的校验和、区块编解码、维度作用域/刷盘与另存接线集成测试。

use mw_coord::Coord;
use mw_save::generation::{DirIo, GenStore};
use mw_save::region_v2::encode_delta;
use mw_save::*;
use mw_world::{
    BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, NameTable, Registry, AIR,
    CHUNK_VOLUME,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const MAIN: &str = "base-overworld";
const NETHER: &str = "base-nether";
const END: &str = "base-end";
const ORB: &str = "industry-orb";
struct TempDir(PathBuf);
impl TempDir {
    fn new(n: &str) -> Self {
        let d = std::env::temp_dir().join(format!("mw-save-w-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn reg() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:glass", 1)).unwrap();
    r
}

fn pos(x: Coord, y: Coord, z: Coord) -> ChunkPos {
    ChunkPos::new(x, y, z)
}

fn filled(r: &Registry, name: &str) -> Chunk {
    Chunk::filled(r.lookup(name).unwrap())
}

fn first(c: Chunk) -> BlockId {
    c.iter().next().unwrap().1
}

fn corrupt<T>(res: Result<T, SaveError>) {
    assert!(matches!(res, Err(SaveError::Corrupt(_))));
}

#[test]
fn checksum_algo_metadata_hex_and_wire_rejection() {
    assert_eq!(ChecksumAlgo::from_id(1), Some(ChecksumAlgo::Fnv1a32));
    assert_eq!(ChecksumAlgo::from_id(2), Some(ChecksumAlgo::Fast64));
    assert_eq!(
        (ChecksumAlgo::Fnv1a32.id(), ChecksumAlgo::Fast64.id()),
        (1, 2)
    );
    for bad in [0u8, 3, 255] {
        assert_eq!(ChecksumAlgo::from_id(bad), None);
    }
    assert_eq!(
        ChecksumAlgo::from_name("fnv1a32"),
        Some(ChecksumAlgo::Fnv1a32)
    );
    assert_eq!(
        ChecksumAlgo::from_name("fast64"),
        Some(ChecksumAlgo::Fast64)
    );
    assert_eq!(ChecksumAlgo::from_name("unknown"), None);

    let data = b"save-checksum-wiring-payload";
    assert_eq!(
        ChecksumAlgo::Fnv1a32.compute(data),
        u64::from(fnv1a_32(data))
    );
    assert_eq!(ChecksumAlgo::Fast64.compute(data), fast_checksum64(data));
    assert_eq!(
        ChecksumAlgo::parse_hex("ABCDEF01"),
        Some((ChecksumAlgo::Fnv1a32, 0xabcdef01))
    );
    assert_eq!(
        ChecksumAlgo::parse_hex("0123456789ABCDEF"),
        Some((ChecksumAlgo::Fast64, 0x0123_4567_89ab_cdef))
    );
    for bad in ["", "1234", "zzzzzzzz", "0123456789abcdeg"] {
        assert_eq!(ChecksumAlgo::parse_hex(bad), None);
    }

    let mut state = encode_state_v2(data);
    assert_eq!(decode_state(&state).unwrap(), data);
    state[6] ^= 0x10;
    corrupt(decode_state(&state));
    let mut bad_algo = encode_state_v2(data);
    bad_algo[4] = 9;
    assert!(matches!(
        decode_state(&bad_algo),
        Err(SaveError::Version(9))
    ));

    let mut entries = BTreeMap::new();
    entries.insert(
        pos(0, 0, 0),
        encode_chunk(&Chunk::filled(BlockId(1)), &|id| id),
    );
    let mut region = encode_region_v2(&entries);
    assert_eq!(decode_region(&region).unwrap(), entries);
    *region.last_mut().unwrap() ^= 0x01;
    corrupt(decode_region(&region));
}

#[test]
fn chunk_codec_roundtrip_remap_and_corrupt_rejection() {
    assert_eq!(encode_chunk(&Chunk::filled(BlockId(1)), &|id| id).len(), 6);
    let mut alt = Chunk::filled(BlockId(1));
    for i in 0..CHUNK_VOLUME {
        alt.set(
            LocalPos::from_index(i),
            BlockId(if i % 2 == 0 { 1 } else { 2 }),
        );
    }
    let saved = encode_chunk(&alt, &|id| BlockId(if id.0 == 1 { 2 } else { 1 }));
    assert_eq!(saved.len(), CHUNK_VOLUME * 6);

    let r = reg();
    let names =
        |a: &str, b: &str| NameTable::from_names(vec!["".into(), a.into(), b.into()]).remap_to(&r);
    let remap = names("base:glass", "base:stone");
    assert_eq!(decode_chunk(&saved, &remap).unwrap(), alt);
    let miss = names("base:removed", "base:stone");
    assert_eq!(miss.missing(), &["base:removed".to_string()]);
    let dec = decode_chunk(&saved, &miss).unwrap();
    assert_eq!(dec.get(LocalPos::from_index(0)), BlockId(1));
    assert_eq!(dec.get(LocalPos::from_index(1)), AIR);

    let run = |len: usize| {
        let mut b = (len as u16).to_le_bytes().to_vec();
        b.extend_from_slice(&1u32.to_le_bytes());
        b
    };
    for bad in [
        vec![],
        vec![1, 2, 3, 4, 5],
        run(0),
        run(CHUNK_VOLUME + 1),
        run(CHUNK_VOLUME - 1),
    ] {
        corrupt(decode_chunk(&bad, &remap));
    }
}

#[test]
fn dimscope_nesting_main_noop_and_legacy_rejection() {
    let tmp = TempDir::new("dimscope");
    let r = reg();
    let mut s = DirStore::create_generational(tmp.0.join("gen"), &r, WorldMeta::default()).unwrap();
    corrupt(s.declare_dimension(MAIN));
    corrupt(s.declare_dimension("bad slug!"));

    s.begin_batch();
    s.in_dimension(MAIN, |d| d.write_state("slot", b"main-v1").unwrap());
    s.in_dimension(NETHER, |outer| {
        outer.write_state("slot", b"nether-v1").unwrap();
        outer.in_dimension(END, |inner| inner.write_state("slot", b"end-v1").unwrap());
        assert_eq!(outer.read_state("slot").unwrap().unwrap(), b"nether-v1");
    });
    assert_eq!(s.read_state("slot").unwrap().unwrap(), b"main-v1");
    s.flush().unwrap();

    s.begin_batch();
    s.in_dimension(NETHER, |d| {
        d.write_state("slot", b"nether-v2").unwrap();
        d.remove_state("slot").unwrap();
        assert!(d.read_state("slot").unwrap().is_none());
    });
    s.abort_batch();
    s.in_dimension(NETHER, |d| {
        assert_eq!(d.read_state("slot").unwrap().unwrap(), b"nether-v1")
    });

    let mut leg = DirStore::create_legacy(tmp.0.join("legacy"), &r, WorldMeta::default()).unwrap();
    corrupt(leg.declare_dimension(NETHER));
    corrupt(leg.in_dimension(NETHER, |d| d.get(pos(0, 0, 0))));
}

#[test]
fn fork_terrain_guards_and_background_refusal() {
    let tmp = TempDir::new("guards");
    let r = reg();
    let mut s = DirStore::create_generational(tmp.0.join("src"), &r, WorldMeta::default()).unwrap();
    s.put(pos(0, 0, 0), &filled(&r, "base:stone"));
    corrupt(s.fork_terrain(tmp.0.join("out-dirty-main"), &r));
    s.flush().unwrap();

    s.in_dimension(NETHER, |d| d.put(pos(0, 0, 0), &filled(&r, "base:glass")));
    corrupt(s.fork_terrain(tmp.0.join("out-dirty-dim"), &r));
    s.flush().unwrap();

    let occupied = tmp.0.join("occupied");
    fs::create_dir_all(&occupied).unwrap();
    fs::write(occupied.join("world.txt"), b"existing").unwrap();
    corrupt(s.fork_terrain(&occupied, &r));

    s.enable_background().unwrap();
    corrupt(s.fork_terrain(tmp.0.join("out-bg"), &r));
}

#[test]
fn gens_fork_resets_generation_flattens_deltas_and_preserves_order() {
    let tmp = TempDir::new("gens-fork");
    let r = reg();
    let (src_dir, out_dir) = (tmp.0.join("src"), tmp.0.join("out"));
    let (p0, p1) = (pos(0, 0, 0), pos(1, 0, 0));

    let mut s = DirStore::create_generational(&src_dir, &r, WorldMeta::default()).unwrap();
    s.begin_batch();
    s.put(p0, &filled(&r, "base:stone"));
    s.write_state("meta", b"main-state").unwrap();
    s.declare_dimension(ORB).unwrap();
    s.declare_dimension(END).unwrap();
    s.in_dimension(NETHER, |d| {
        d.put(p0, &filled(&r, "base:glass"));
        d.write_state("meta", b"nether-state").unwrap();
    });
    s.flush().unwrap();
    drop(s);

    let mut g = GenStore::open(DirIo::new(&src_dir).unwrap()).unwrap();
    let mut patch = BTreeMap::new();
    patch.insert(p1, encode_chunk(&filled(&r, "base:glass"), &|id| id));
    let mut tx = g.begin_commit();
    tx.put_region_delta([0, 0, 0], encode_delta(&patch));
    tx.put_region_delta_in(NETHER, [0, 0, 0], encode_delta(&patch));
    tx.commit(0).unwrap();
    assert!(g.manifest().unwrap().gen > 1);
    drop(g);

    let forked = DirStore::open(&src_dir, &r)
        .unwrap()
        .fork_terrain(&out_dir, &r)
        .unwrap();
    assert_eq!(forked.generation(), Some(1));
    assert_eq!(forked.dimension_slugs(), vec![END, NETHER, ORB]);
    drop(forked);

    let mut reopened = DirStore::open(&out_dir, &r).unwrap();
    assert_eq!(reopened.generation(), Some(1));
    let (stone, glass) = (
        r.lookup("base:stone").unwrap(),
        r.lookup("base:glass").unwrap(),
    );
    assert_eq!(first(reopened.get(p0).unwrap().unwrap()), stone);
    assert_eq!(first(reopened.get(p1).unwrap().unwrap()), glass);
    assert_eq!(reopened.read_state("meta").unwrap().unwrap(), b"main-state");
    reopened.in_dimension(NETHER, |d| {
        assert_eq!(first(d.get(p0).unwrap().unwrap()), glass);
        assert_eq!(first(d.get(p1).unwrap().unwrap()), glass);
        assert_eq!(d.read_state("meta").unwrap().unwrap(), b"nether-state");
    });
}

#[test]
fn legacy_fork_copies_valid_rejects_corrupt_and_cleans_up() {
    let tmp = TempDir::new("legacy-fork");
    let r = reg();
    let src_dir = tmp.0.join("src");
    let p = pos(0, 0, 0);
    let mut s = DirStore::create_legacy(&src_dir, &r, WorldMeta::default()).unwrap();
    s.put(p, &filled(&r, "base:stone"));
    s.write_state("cfg", b"ok").unwrap();
    s.flush().unwrap();

    let out_ok = tmp.0.join("out-ok");
    drop(s.fork_terrain(&out_ok, &r).unwrap());
    let mut check = DirStore::open(&out_ok, &r).unwrap();
    assert_eq!(
        first(check.get(p).unwrap().unwrap()),
        r.lookup("base:stone").unwrap()
    );
    assert_eq!(check.read_state("cfg").unwrap().unwrap(), b"ok");

    fs::write(src_dir.join("state.cfg.mws"), b"corrupt").unwrap();
    let out_bad = tmp.0.join("out-bad");
    corrupt(s.fork_terrain(&out_bad, &r));
    assert!(!out_bad.exists());
}
