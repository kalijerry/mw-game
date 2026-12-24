//! 从 `integrity` 拆出：`meta_rejects_bad_header_zero_version_and_malformed_spawn`、`read_state_handles_missing_and_unreadable`、`read_checked_preserves_corrupt_file` 等。

use super::*;

#[test]
fn meta_rejects_bad_header_zero_version_and_malformed_spawn() {
    let now = |rest: &str| format!("mw-world-save {FORMAT_VERSION}{rest}");
    for bad in [
        "mw-world-save 0\nseed 1\n".to_string(),
        "mw-world-save1\nseed 1\n".into(),
        "mw-world-save  1\nseed 1\n".into(),
        now(" extra\nseed 1\n"),
        now("\nseed 1\nspawn 1 bad 2 x 3\n"),
        now("\nseed 1\nspawn 1 2\n"),
        now("\nseed 1\nspawn 1 2 3 4\n"),
    ] {
        assert!(
            matches!(WorldMeta::from_text(&bad), Err(SaveError::Corrupt(_))),
            "expected Corrupt for {bad:?}"
        );
    }
    assert!(matches!(
        WorldMeta::from_text("mw-world-save 2\nseed 1\n"),
        Err(SaveError::Version(2))
    ));
    let ok = WorldMeta::from_text(&now("\nseed 1\nspawn -1 2 3\n")).unwrap();
    assert_eq!(ok.spawn, Some([-1, 2, 3]));
}

#[test]
fn read_state_handles_missing_and_unreadable() {
    let dir = temp("state-io");
    let reg = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    assert!(store.read_state("missing").unwrap().is_none());

    fs::create_dir(dir.join("state.bad.mws")).unwrap();
    assert!(matches!(store.read_state("bad"), Err(SaveError::Io(_))));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_checked_preserves_corrupt_file() {
    let dir = temp("read-checked-corrupt");
    let reg = registry(&["stone"]);
    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    store.flush().unwrap();
    let store = DirStore::open(&dir, &reg).unwrap();
    let path = dir.join("r.0.0.0.mwr");
    let raw = b"corrupt-region-bytes";
    fs::write(&path, raw).unwrap();

    assert!(matches!(
        store.read_checked(ChunkPos::new(0, 0, 0)),
        Err(SaveError::Corrupt(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), raw);
    assert!(!dir.join("r.0.0.0.corrupt").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fork_terrain_rejects_existing_and_dirty_and_cleans_up_on_failure() {
    let dir = temp("fork-src");
    let existing = temp("fork-existing");
    let partial = temp("fork-partial");
    let reg = registry(&["stone"]);

    let mut store = DirStore::create_legacy(&dir, &reg, WorldMeta::default()).unwrap();
    let _existing_store = DirStore::create_legacy(&existing, &reg, WorldMeta::default()).unwrap();

    // 脏区块拒绝另存。
    store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(BlockId(1)));
    assert!(matches!(
        store.fork_terrain(&partial, &reg),
        Err(SaveError::Corrupt(_))
    ));
    assert!(!partial.exists());

    // 已有存档目录拒绝另存且不删原目录。
    store.flush().unwrap();
    assert!(matches!(
        store.fork_terrain(&existing, &reg),
        Err(SaveError::Corrupt(_))
    ));
    assert!(existing.join("world.txt").exists());

    // 中途校验失败时清理新建目标目录。
    let bad_region = dir.join("r.1.0.0.mwr");
    fs::write(&bad_region, b"not-a-region").unwrap();
    assert!(store.fork_terrain(&partial, &reg).is_err());
    assert!(!partial.exists());

    // 修复后可复用同一目标路径另存成功。
    fs::remove_file(&bad_region).unwrap();
    let mut forked = store.fork_terrain(&partial, &reg).unwrap();
    assert_eq!(
        uniform_at(&mut forked, ChunkPos::new(0, 0, 0)),
        Some(BlockId(1))
    );

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&existing);
    let _ = fs::remove_dir_all(&partial);
}
