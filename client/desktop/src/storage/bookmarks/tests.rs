//! 独立收藏文件的原子写、损坏隔离与旧版 `Settings.bookmarks` 单向迁移测试。

use super::*;
use mw_items::{BookmarkStore, GroupMode};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(1);

fn temp_root(name: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-bm-{name}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn missing_file_with_legacy_keys_migrates_once_and_is_idempotent() {
    let dir = temp_root("migrate");
    let legacy = vec!["iron_ingot".into(), "gear".into(), "iron_ingot".into()];
    let (migrated, notice, failed) = load_from(&dir, None, &legacy);
    assert!(notice.is_none(), "{notice:?}");
    assert!(failed.is_none());
    assert_eq!(migrated.legacy_item_keys(), vec!["iron_ingot", "gear"]);
    assert!(dir.join(FILE).is_file());

    // 再次加载传入不同的旧列表时，应读取已落盘的独立文件而不覆写。
    let mut updated = migrated.clone();
    updated.create_group("chain", GroupMode::ChainMode);
    save_to(&dir, None, &updated.to_json()).unwrap();
    let (reloaded, notice2, _) = load_from(&dir, None, &["copper_ingot".into()]);
    assert!(notice2.is_none());
    assert_eq!(reloaded, updated);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_json_degrades_safely_and_preserves_backups_without_overwriting() {
    let dir = temp_root("corrupt");
    let raw1 = b"{broken-json-1";
    fs::write(dir.join(FILE), raw1).unwrap();
    let (empty, notice, _) = load_from(&dir, None, &["iron_ingot".into()]);
    assert!(empty.is_empty());
    assert!(notice.is_some());
    assert_eq!(fs::read(dir.join(format!("{FILE}.corrupt"))).unwrap(), raw1);
    assert!(!dir.join(FILE).exists());

    // 再次遇到损坏文件时递增编号，不覆盖第一次的损坏备份。
    let raw2 = b"{broken-json-2";
    fs::write(dir.join(FILE), raw2).unwrap();
    let (empty2, notice2, _) = load_from(&dir, None, &[]);
    assert!(empty2.is_empty());
    assert!(notice2.is_some());
    assert_eq!(fs::read(dir.join(format!("{FILE}.corrupt"))).unwrap(), raw1);
    assert_eq!(
        fs::read(dir.join(format!("{FILE}.1.corrupt"))).unwrap(),
        raw2
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unwritable_primary_falls_back_and_total_failure_keeps_migrated_data_and_cleans_tmp() {
    let root = temp_root("fallback");
    let blocked = root.join("blocked");
    fs::write(&blocked, b"file-not-dir").unwrap();
    let other = root.join("other");
    let (migrated, moved, failed) = load_from(&blocked, Some(&other), &["gear".into()]);
    assert!(moved.is_some());
    assert!(failed.is_none());
    assert_eq!(migrated.legacy_item_keys(), vec!["gear"]);
    assert!(other.join(FILE).is_file());

    // 无备用目录且目标路径被非空目录占住时：保留迁移结果、返回待落盘 JSON 且不残留 .tmp 文件。
    let stuck = root.join("stuck");
    fs::create_dir_all(stuck.join(FILE).join("keep")).unwrap();
    let (kept, err, pending) = load_from(&stuck, None, &["iron_ingot".into()]);
    assert_eq!(kept.legacy_item_keys(), vec!["iron_ingot"]);
    assert!(err.is_some());
    assert_eq!(
        BookmarkStore::from_json(pending.as_deref().unwrap()).unwrap(),
        kept
    );
    assert_eq!(fs::read_dir(&stuck).unwrap().count(), 1);
    let _ = fs::remove_dir_all(&root);
}
