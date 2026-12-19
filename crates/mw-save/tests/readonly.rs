//! `DirStore::open_readonly` 零修改保证与跨布局只读辅助接口测试。

use mw_save::{
    current_generation_files, is_generational_dir, is_world_dir, legacy_snapshot_files,
    read_world_meta, ChunkStore, DirStore, StateStore, WorldMeta,
};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-save-ro-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut map = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        map.insert(name, fs::read(entry.path()).unwrap());
    }
    map
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

#[test]
fn open_readonly_never_modifies_generational_dir_with_tmp_and_orphans() {
    let dir = temp_dir("gen");
    let reg = registry();
    let mut store = DirStore::create_generational(
        &dir,
        &reg,
        WorldMeta {
            seed: 42,
            spawn: Some([1, 2, 3]),
            ..Default::default()
        },
    )
    .unwrap();
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 2, 3), BlockId(1));
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.write_state("alpha", b"hello").unwrap();
    store.flush().unwrap();
    drop(store);

    // 预置崩溃残留的临时文件、受管孤儿文件与非受管侧车文件。
    fs::write(dir.join("save.99.manifest.tmp"), b"half").unwrap();
    fs::write(dir.join("r.9.9.9.1.mwr.tmp"), b"torn").unwrap();
    fs::write(dir.join("r.8.8.8.1.mwr"), b"orphan").unwrap();
    fs::write(dir.join("state.stale.1.mws"), b"stale").unwrap();
    fs::write(dir.join("player.json"), b"{}").unwrap();
    fs::write(dir.join("map.bin"), b"mapdata").unwrap();
    let before = snapshot(&dir);

    assert!(is_world_dir(&dir));
    assert!(is_generational_dir(&dir));
    assert_eq!(read_world_meta(&dir).unwrap().seed, 42);
    assert!(current_generation_files(&dir).is_some());

    let mut ro = DirStore::open_readonly(&dir, &reg).unwrap();
    assert!(ro.is_readonly());
    assert!(ro.has_state("alpha").unwrap());
    assert!(!ro.has_state("missing").unwrap());
    assert_eq!(
        ro.read_state_checked("alpha").unwrap().as_deref(),
        Some(b"hello".as_slice())
    );
    assert_eq!(
        ro.read_state("alpha").unwrap().as_deref(),
        Some(b"hello".as_slice())
    );
    assert!(ro.state_mtime("alpha").unwrap().is_none());
    assert_eq!(
        ro.read_checked(ChunkPos::new(0, 0, 0))
            .unwrap()
            .unwrap()
            .get(LocalPos::new(1, 2, 3)),
        BlockId(1)
    );
    assert!(ro.write_state("alpha", b"nope").is_err());
    assert!(ro.remove_state("alpha").is_err());
    assert!(ro.update_meta(|m| m.seed = 9).is_err());
    assert!(ro.flush().is_err());
    drop(ro);

    assert_eq!(snapshot(&dir), before, "只读打开不得增删改任何文件");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_readonly_never_modifies_legacy_dir_with_tmp_orphans_and_corrupt() {
    let dir = temp_dir("legacy");
    let reg = registry();
    let mut store = DirStore::create(
        &dir,
        &reg,
        WorldMeta {
            seed: 7,
            spawn: Some([0, 64, 0]),
            ..Default::default()
        },
    )
    .unwrap();
    store.write_state("good", b"ok").unwrap();
    store.flush().unwrap();
    drop(store);

    fs::write(dir.join("r.0.0.0.mwr"), b"corrupt-region").unwrap();
    fs::write(dir.join("state.bad.mws"), b"corrupt-state").unwrap();
    fs::write(dir.join("state.bad.tmp123"), b"half").unwrap();
    fs::write(dir.join("waypoints.txt"), b"wp a\t1 2 3\n").unwrap();
    let before = snapshot(&dir);

    assert!(is_world_dir(&dir));
    assert!(!is_generational_dir(&dir));
    assert_eq!(read_world_meta(&dir).unwrap().seed, 7);
    assert!(current_generation_files(&dir).is_none());
    let listed = legacy_snapshot_files(&[ChunkPos::new(0, 0, 0)], &["good"]);
    assert_eq!(listed, vec!["r.0.0.0.mwr", "state.good.mws"]);

    let mut ro = DirStore::open_readonly(&dir, &reg).unwrap();
    assert!(ro.is_readonly());
    assert!(ro.has_state("good").unwrap());
    assert!(ro.state_mtime("good").unwrap().is_some());
    assert_eq!(
        ro.read_state_checked("good").unwrap().as_deref(),
        Some(b"ok".as_slice())
    );
    assert!(ro.read_state_checked("bad").is_err());
    assert!(ro.read_state("bad").is_err());
    assert!(ro.read_checked(ChunkPos::new(0, 0, 0)).is_err());
    assert!(ro.get(ChunkPos::new(0, 0, 0)).is_ok());
    assert!(ro.write_state("good", b"nope").is_err());
    assert!(ro.flush().is_err());
    drop(ro);

    assert_eq!(
        snapshot(&dir),
        before,
        "旧布局只读打开不得改名损坏文件或清理临时文件"
    );
    let _ = fs::remove_dir_all(&dir);
}
