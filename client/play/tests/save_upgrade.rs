//! `VoxelGame` 存档锁、生成器版本钉选与未知版本拒绝打开测试。

mod kit;
use kit::cfg_single as cfg;
use mw_play::VoxelGame;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn temp_dir(name: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-pin-{name}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn new_world_writes_v1_generator_pin_and_locks_directory() {
    let d = temp_dir("pin-lock");
    let game = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    assert!(d.join(".mw-lock").exists());

    let text = mw_save::read_world_meta(&d).unwrap();
    assert_eq!(
        text.records.get("generator.version").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        text.records.get("generator.preset").map(String::as_str),
        Some("standard")
    );

    let concurrent = VoxelGame::open(Some(d.clone()), 2026, cfg());
    assert!(concurrent.is_err(), "同一存档目录不允许并发打开");

    drop(game);
    assert!(!d.join(".mw-lock").exists());

    let reopened = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    drop(reopened);
    let _ = fs::remove_dir_all(d);
}
