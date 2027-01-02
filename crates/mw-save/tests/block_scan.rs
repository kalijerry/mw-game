//! 只读块索引与开档区域长度预检的回归用例。
use mw_save::generation::{DirIo, GenStore};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry, AIR};
use std::fs;
use std::path::PathBuf;

fn workspace(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("block-scan-{name}-{}-{nonce}", std::process::id()));
    fs::create_dir(&path).unwrap();
    path
}

#[test]
fn checks_runs_after_remapping_and_does_not_cache_regions() {
    let dir = workspace("runs");
    let mut first = Registry::new();
    first.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(&dir, &first, WorldMeta::default()).unwrap();
    let mut mixed = Chunk::filled(AIR);
    mixed.set(LocalPos::from_index(4095), BlockId(1));
    let a = ChunkPos::new(-1, 0, 0);
    let b = ChunkPos::new(0, 0, 0);
    // 多批次中重复执行最后一批、漏掉其他批次，结果仍须完整且不重复。
    mw_save::generation::set_scan_scheduler(|n, check| {
        check(n - 1);
        check(n - 1);
    });
    for x in 1..=65 {
        store.put(ChunkPos::new(x * 8, 0, 0), &Chunk::filled(AIR));
    }
    let c = ChunkPos::new(66 * 8, 0, 0);
    store.put(c, &mixed);
    store.put(a, &mixed);
    store.put(b, &Chunk::filled(BlockId(1)));
    store.flush().unwrap();
    store.put(b, &Chunk::filled(AIR));
    store.flush().unwrap();
    assert!(store.scan_saved_blocks(|_| true).is_none());
    drop(store);

    let mut second = Registry::new();
    second.register(BlockDef::solid("base:sand", 1)).unwrap();
    second.register(BlockDef::solid("base:stone", 1)).unwrap();
    let save = DirStore::open_readonly(&dir, &second).unwrap();
    assert_eq!(
        save.scan_saved_blocks(|id| id == BlockId(2)),
        Some(vec![a, c])
    );
    assert_eq!(save.scan_saved_blocks(|id| id == BlockId(1)), Some(vec![]));
    assert_eq!(save.cached_regions(), 0);
    drop(save);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn truncated_delta_falls_back_and_missing_shared_base_rejects_both() {
    let dir = workspace("length");
    let mut store = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = store.begin_commit();
    tx.set_meta(vec![1]);
    tx.put_region([0; 3], vec![1; 20]);
    tx.commit(0).unwrap();
    let mut tx = store.begin_commit();
    tx.put_region_delta([0; 3], vec![2; 8]);
    tx.commit(1).unwrap();
    let open = || GenStore::open(DirIo::open_readonly(&dir).unwrap());
    assert_eq!(open().unwrap().generation(), 2);
    let cur = store.manifest().unwrap();
    let delta = dir.join(&cur.region_deltas[&[0; 3]][0].name);
    let base = dir.join(&cur.regions[&[0; 3]].name);
    fs::write(delta, [0]).unwrap();
    assert_eq!(open().unwrap().generation(), 1);
    fs::remove_file(base).unwrap();
    assert!(open().is_err());
    fs::remove_dir_all(dir).unwrap();
}
