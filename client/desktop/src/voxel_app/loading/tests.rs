//! 加载状态机、坏档回退、取消清理与过期结果丢弃测试。

mod delays;

use super::state::{remove_incomplete_dir, LoadStep, LoadingCoordinator, NewDirGuard};
use super::worker::continue_flow::{
    build_continue_failure, build_continue_notes, run_continue_with, ContinueHooks,
};
use super::worker::{PreparedWorld, WorkerMsg};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_ui::loading_screen::{LoadingKind, LoadingPhase};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("mw-loading-{tag}-{}-{nanos}", std::process::id()))
}

pub(super) fn memory_prepared() -> PreparedWorld {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let game = VoxelGame::new(7, cfg).unwrap();
    PreparedWorld {
        world: None,
        created_dir: None,
        settings: mw_ui::Settings::default(),
        radius_h: 2,
        game,
        notes: Vec::new(),
    }
}

#[test]
fn state_machine_debounces_discards_stale_and_supports_retry() {
    let mut coord = LoadingCoordinator::new();
    let first = coord
        .begin(LoadingKind::Create, LoadingPhase::PrepareDir)
        .unwrap();
    assert_eq!(
        coord.begin(LoadingKind::Load, LoadingPhase::ScanSaves),
        None
    );
    assert!(coord.mark_first_frame_drawn() && !coord.mark_first_frame_drawn());

    let (new_dir, existing) = (temp_dir("new-world"), temp_dir("existing-world"));
    std::fs::create_dir_all(&new_dir).unwrap();
    std::fs::create_dir_all(&existing).unwrap();
    std::fs::write(existing.join("world.txt"), "keep").unwrap();
    coord.record_created_dir(first, new_dir.clone());
    assert!(!coord.on_phase(first + 99, LoadingPhase::LoadWorld));
    assert!(!coord.on_prepared(first + 99));
    let to_clean = coord.fail(first);
    assert_eq!(to_clean.as_deref(), Some(new_dir.as_path()));
    remove_incomplete_dir(to_clean.as_deref());
    assert!(!new_dir.exists() && existing.join("world.txt").exists());

    let second = coord
        .begin(LoadingKind::Load, LoadingPhase::ValidateSave)
        .unwrap();
    assert_ne!(first, second);
    assert!(coord.mark_first_frame_drawn());
    assert!(!coord.on_phase(first, LoadingPhase::LoadWorld));
    assert!(!coord.on_prepared(first));
    assert!(coord.on_prepared(second) && coord.step == LoadStep::PrepareAudio);
    assert!(coord.finish_ready(second) && coord.step == LoadStep::Ready);
    let _ = std::fs::remove_dir_all(&existing);
}

#[test]
fn continue_skips_bad_save_and_all_fail_preserves_existing_saves() {
    let root = temp_dir("continue");
    let (bad, good) = (root.join("bad-newest"), root.join("good-older"));
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::create_dir_all(&good).unwrap();
    std::fs::write(bad.join("world.txt"), "corrupt-keep").unwrap();
    std::fs::write(good.join("world.txt"), "valid-keep").unwrap();

    let (tx, rx) = mpsc::channel();
    let cancel = AtomicBool::new(false);
    let calls = AtomicUsize::new(0);
    let hooks = ContinueHooks {
        scan: &|| {
            (
                vec![bad.clone(), good.clone()],
                vec![("meta-bad".into(), "bad".into())],
            )
        },
        open_one: &|dir, _, _| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                assert_eq!(dir, bad);
                Err("damaged".into())
            } else {
                assert_eq!(dir, good);
                Ok(Some(memory_prepared()))
            }
        },
    };
    run_continue_with(1, &cancel, &tx, &hooks);
    let (mut saw_retry, mut prepared) = (false, None);
    for msg in rx.try_iter() {
        match msg {
            WorkerMsg::Detail { text: Some(_), .. } => saw_retry = true,
            WorkerMsg::Prepared { prepared: p, .. } => prepared = Some(p),
            _ => {}
        }
    }
    assert!(saw_retry && prepared.unwrap().notes.len() >= 2);
    assert!(build_continue_notes(None, &["x".into()])[0].contains("x"));

    let (tx2, rx2) = mpsc::channel();
    let fail_hooks = ContinueHooks {
        scan: &|| (vec![bad.clone()], Vec::new()),
        open_one: &|_, _, _| Err("broken".into()),
    };
    run_continue_with(2, &cancel, &tx2, &fail_hooks);
    let failed = rx2
        .try_iter()
        .find_map(|m| match m {
            WorkerMsg::Failed { error, .. } => Some(error),
            _ => None,
        })
        .unwrap();
    assert!(failed.contains("broken") && build_continue_failure(None, &[]).contains("没有可继续"));
    assert_eq!(
        std::fs::read_to_string(bad.join("world.txt")).unwrap(),
        "corrupt-keep"
    );
    assert_eq!(
        std::fs::read_to_string(good.join("world.txt")).unwrap(),
        "valid-keep"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_dir_guard_removes_only_incomplete_new_directory() {
    let root = temp_dir("guard");
    let (new_dir, old_dir) = (root.join("created"), root.join("existing"));
    std::fs::create_dir_all(&new_dir).unwrap();
    std::fs::create_dir_all(&old_dir).unwrap();
    std::fs::write(new_dir.join("partial"), "x").unwrap();
    std::fs::write(old_dir.join("world.txt"), "intact").unwrap();
    let slot = Arc::new(Mutex::new(None));
    {
        let mut guard = NewDirGuard::new(slot.clone());
        guard.arm(new_dir.clone());
    }
    assert!(!new_dir.exists() && slot.lock().unwrap().is_none());
    assert_eq!(
        std::fs::read_to_string(old_dir.join("world.txt")).unwrap(),
        "intact"
    );
    let _ = std::fs::remove_dir_all(&root);
}
