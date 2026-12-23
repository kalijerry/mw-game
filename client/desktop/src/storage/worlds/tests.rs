use super::*;
use std::time::{Duration, SystemTime};

/// 当前版本的存档元数据，后面接 `rest`。
fn meta(rest: &str) -> String {
    format!("mw-world-save {}\n{rest}", mw_save::FORMAT_VERSION)
}

fn make_world(root: &Path, slug: &str, text: &str, age_secs: u64) -> super::super::SavedWorld {
    let dir = root.join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("world.txt"), text).unwrap();
    super::super::SavedWorld {
        dir,
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(age_secs),
    }
}

#[test]
fn continue_candidates_skips_corrupt_newest_and_falls_back_to_valid_world() {
    let root = std::env::temp_dir().join(format!("mw-continue-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let newest_bad = make_world(&root, "newest-corrupt", "not-a-valid-save\n", 300);
    let missing_spawn = make_world(
        &root,
        "missing-spawn",
        &meta("seed 7\nrecord overrides ok\nnames 1\nbase:air\n"),
        250,
    );
    let missing_overrides = make_world(
        &root,
        "missing-overrides",
        &meta("seed 7\nspawn 0 64 0\nnames 1\nbase:air\n"),
        200,
    );
    let valid_older = make_world(
        &root,
        "valid-older",
        &meta("seed 42\nspawn 0 64 0\nrecord overrides \nnames 1\nbase:air\n"),
        100,
    );
    let valid_dir = valid_older.dir.clone();

    let (candidates, skipped) = classify_continue_worlds(vec![
        newest_bad,
        missing_spawn,
        missing_overrides,
        valid_older,
    ]);
    assert_eq!(candidates, vec![valid_dir]);
    assert_eq!(skipped.len(), 3);
    assert_eq!(skipped[0].0, "newest-corrupt");
    assert_eq!(skipped[1].0, "missing-spawn");
    assert_eq!(skipped[2].0, "missing-overrides");
    let notice = format_skipped_notice(&skipped).expect("should report skipped saves");
    assert!(notice.contains("newest-corrupt"));
    assert!(notice.contains("missing-spawn"));
    assert!(notice.contains("missing-overrides"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn selected_world_opens_exact_save_and_never_falls_back_on_corrupt() {
    let root = std::env::temp_dir().join(format!("mw-selected-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let valid_meta = meta("seed 42\nspawn 0 64 0\nrecord overrides \nnames 1\nbase:air\n");
    let first = make_world(&root, "alpha", &valid_meta, 100);
    let second = make_world(&root, "beta", &valid_meta, 200);
    let corrupt = make_world(&root, "bad", "not-a-valid-save\n", 300);

    assert_eq!(check_selected_world(&first.dir), Ok(first.dir.clone()));
    assert_eq!(check_selected_world(&second.dir), Ok(second.dir.clone()));
    let err = check_selected_world(&corrupt.dir).expect_err("corrupt world must fail");
    assert!(err.contains("元数据损坏"), "unexpected error: {err}");
    let missing = root.join("missing");
    let missing_err = check_selected_world(&missing).expect_err("missing world must fail");
    assert!(
        missing_err.contains("无法读取 world.txt"),
        "unexpected error: {missing_err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn check_continue_world_accepts_generational_save() {
    let dir = std::env::temp_dir().join(format!("mw-desk-gen-continue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut meta = mw_save::WorldMeta {
        seed: 9,
        spawn: Some([0, 64, 0]),
        ..Default::default()
    };
    meta.records.insert("overrides".into(), String::new());
    let _ = mw_save::DirStore::create_generational(&dir, &mw_world::Registry::new(), meta).unwrap();
    assert_eq!(check_continue_world(&dir), Ok(()));
    let _ = std::fs::remove_dir_all(&dir);
}
