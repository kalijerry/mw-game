//! 开档后台巡检钉住初始 `N-1` 与静默位翻转捕获测试。

use mw_save::generation::{FaultIo, GenStore, SaveIo, ScrubState};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-save-scrub-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn put_voxel(store: &mut DirStore, v: u32) {
    let mut chunk = Chunk::default();
    if v > 0 {
        chunk.set(LocalPos::new(v as u8, 0, 0), BlockId(1));
    }
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush().unwrap();
}

#[test]
fn pinned_initial_prev_survives_multiple_commits_until_released() {
    let mut store = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = store.begin_commit();
    tx.set_meta(b"m1".to_vec()).put_domain("d", b"v1".to_vec());
    assert_eq!(tx.commit(0).unwrap(), 1);
    let mut tx = store.begin_commit();
    tx.put_domain("d", b"v2".to_vec());
    assert_eq!(tx.commit(0).unwrap(), 2);
    assert_eq!(store.pin_prev(), Some(1));

    // 巡检完成前连续提交第 3、4、5 代，初始第 1 代必须保留。
    for val in [b"v3".as_slice(), b"v4", b"v5"] {
        let mut tx = store.begin_commit();
        tx.put_domain("d", val.to_vec());
        tx.commit(0).unwrap();
    }
    assert_eq!(store.pinned_gen(), Some(1));
    assert!(store.manifest().is_some());
    let io_mid = store.into_io();
    let mid_files = io_mid.list().unwrap();
    assert!(
        mid_files.iter().any(|n| n == "save.1.manifest"),
        "巡检未完成时不得回收初始 N-1：{mid_files:?}"
    );
    assert!(
        mid_files.iter().any(|n| n == "state.d.1.mws"),
        "巡检未完成时不得回收初始 N-1 的文件：{mid_files:?}"
    );
    assert!(
        !mid_files.iter().any(|n| n == "save.2.manifest"),
        "非钉住的中间代可正常回收：{mid_files:?}"
    );

    // 模拟巡检通过：解除钉住后下一次提交回收初始第 1 代。
    let mut store = GenStore::open(io_mid).unwrap();
    store.release_pin();
    let mut tx = store.begin_commit();
    tx.put_domain("d", b"v6".to_vec());
    tx.commit(0).unwrap();
    let final_files = store.into_io().list().unwrap();
    assert!(
        !final_files.iter().any(|n| n == "save.1.manifest"),
        "巡检通过后应回收初始 N-1：{final_files:?}"
    );
    assert!(
        !final_files.iter().any(|n| n == "state.d.1.mws"),
        "{final_files:?}"
    );
}

#[test]
fn background_scrub_releases_pin_on_pass() {
    let dir = temp_dir("pass");
    let reg = registry();
    let mut store = DirStore::create_generational(&dir, &reg, WorldMeta::default()).unwrap();
    put_voxel(&mut store, 1); // gen 2
    put_voxel(&mut store, 2); // gen 3
    drop(store);

    let mut reopened = DirStore::open_writable(&dir, &reg).unwrap();
    assert_eq!(reopened.wait_scrub(), ScrubState::Passed);
    assert_eq!(reopened.pinned_generation(), None);
    assert!(reopened.problems().is_empty());

    // 巡检通过后继续提交，旧的 gen 2 清单应被正常 GC。
    put_voxel(&mut reopened, 3); // gen 4
    put_voxel(&mut reopened, 4); // gen 5
    drop(reopened);
    assert!(!dir.join("save.2.manifest").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn background_scrub_catches_silent_bitflip_and_keeps_initial_prev() {
    let dir = temp_dir("bitflip");
    let reg = registry();
    let mut store = DirStore::create_generational(&dir, &reg, WorldMeta::default()).unwrap();
    put_voxel(&mut store, 1); // gen 2
    put_voxel(&mut store, 2); // gen 3
    drop(store);

    // 在第 3 代区域文件中间翻转 1 位（字节长度不变，模拟静默位翻转）。
    let target = dir.join("r.0.0.0.3.mwr");
    let mut bytes = fs::read(&target).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x01;
    fs::write(&target, &bytes).unwrap();

    let mut reopened = DirStore::open_writable(&dir, &reg).unwrap();
    match reopened.wait_scrub() {
        ScrubState::Failed(errs) => {
            assert!(!errs.is_empty());
            assert!(
                errs[0].contains("r.0.0.0.3.mwr"),
                "错误应指明损坏文件：{errs:?}"
            );
        }
        other => panic!("静默位翻转必须被巡检捕获，实际：{other:?}"),
    }
    assert_eq!(reopened.pinned_generation(), Some(2));
    assert!(!reopened.problems().is_empty());

    // 巡检失败后即使继续提交多代状态域，初始 N-1（gen 2）也绝不得被回收。
    reopened.write_state("s", b"a").unwrap(); // gen 4
    reopened.write_state("s", b"b").unwrap(); // gen 5
    reopened.write_state("s", b"c").unwrap(); // gen 6
    drop(reopened);
    assert!(
        dir.join("save.2.manifest").exists(),
        "巡检失败时绝不能静默丢弃初始 N-1"
    );
    assert!(
        dir.join("r.0.0.0.2.mwr").exists(),
        "初始 N-1 引用的区域文件必须保留"
    );
    let _ = fs::remove_dir_all(&dir);
}
