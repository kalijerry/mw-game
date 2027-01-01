//! Cross-module wiring tests for `mw-crashdump`.
//!
//! Covers configuration defaults and file naming, disabled `write_dump` gating,
//! helper entry no-op behavior, and deterministic `prune` rotation/tolerance
//! without invoking the platform self-dump helper subprocess.

use mw_crashdump::{dump_file_name, prune, run_helper_if_requested, write_dump, DumpConfig};
use mw_crashdump::{ENV_ENABLE, ENV_MAX_FILES};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "mw-crashdump-wiring-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create isolated temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write_with_mtime(&self, name: &str, bytes: &[u8], secs_since_epoch: u64) -> PathBuf {
        let file_path = self.path.join(name);
        let mut file = File::create(&file_path).expect("create fixture file");
        std::io::Write::write_all(&mut file, bytes).expect("write fixture bytes");
        let mtime = SystemTime::UNIX_EPOCH + Duration::from_secs(secs_since_epoch);
        file.set_modified(mtime).expect("set deterministic mtime");
        file_path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn remaining_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read temp dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn config_defaults_and_file_name_boundaries() {
    let dir = PathBuf::from("local-dumps");
    let cfg = DumpConfig::new(&dir);
    assert!(!cfg.enabled);
    assert_eq!(cfg.dir, dir);
    assert_eq!(cfg.max_files, 3);
    assert_eq!(cfg.max_total_bytes, 1 << 30);

    assert_eq!(ENV_ENABLE, "MW_DUMP");
    assert_eq!(ENV_MAX_FILES, "MW_DUMP_MAX_FILES");

    assert_eq!(dump_file_name(0), "crash-0.dmp");
    assert_eq!(dump_file_name(42), "crash-42.dmp");
    assert_eq!(dump_file_name(u64::MAX), format!("crash-{}.dmp", u64::MAX));

    if std::env::var_os(ENV_ENABLE).is_none() && std::env::var_os(ENV_MAX_FILES).is_none() {
        let env_cfg = DumpConfig::from_env(&dir);
        assert!(!env_cfg.enabled);
        assert_eq!(env_cfg.dir, dir);
        assert_eq!(env_cfg.max_files, 3);
        assert_eq!(env_cfg.max_total_bytes, 1 << 30);
    }
}

#[test]
fn disabled_write_dump_skips_dir_creation_and_pruning() {
    let missing_parent = TempDir::new("disabled-missing");
    let nested = missing_parent.path().join("dumps");
    let cfg = DumpConfig::new(&nested);
    assert!(write_dump(&cfg, 100)
        .expect("disabled write succeeds")
        .is_none());
    assert!(
        !nested.exists(),
        "disabled write must not create output dir"
    );

    let existing = TempDir::new("disabled-existing");
    let oldest = dump_file_name(1);
    let middle = dump_file_name(2);
    let newest = dump_file_name(3);
    existing.write_with_mtime(&oldest, b"old", 10);
    existing.write_with_mtime(&middle, b"mid", 20);
    existing.write_with_mtime(&newest, b"new", 30);

    let mut strict_cfg = DumpConfig::new(existing.path());
    strict_cfg.enabled = false;
    strict_cfg.max_files = 1;
    strict_cfg.max_total_bytes = 1;

    assert!(write_dump(&strict_cfg, 4)
        .expect("disabled write with strict limits succeeds")
        .is_none());
    assert_eq!(
        remaining_names(existing.path()),
        vec![oldest, middle, newest],
        "disabled write must not prune existing dumps"
    );
}

#[test]
fn helper_entry_is_noop_when_unset() {
    if std::env::var_os("MW_CRASHDUMP_HELPER").is_none() {
        run_helper_if_requested();
    }
}

#[test]
fn prune_tie_breaks_deterministically_by_file_name() {
    let dir = TempDir::new("tie-break");
    let same_time = 1_700_000_000;
    let first = dump_file_name(1);
    let second = dump_file_name(2);
    let third = dump_file_name(3);
    dir.write_with_mtime(&third, &[0xAA; 16], same_time);
    dir.write_with_mtime(&first, &[0xBB; 16], same_time);
    dir.write_with_mtime(&second, &[0xCC; 16], same_time);

    let removed = prune(dir.path(), 1, u64::MAX).expect("prune with equal mtimes");
    assert_eq!(removed, 2);
    assert_eq!(remaining_names(dir.path()), vec![third]);

    // Repeating with the same limits is a no-op.
    assert_eq!(prune(dir.path(), 1, u64::MAX).expect("second prune"), 0);
}

#[test]
fn prune_prioritizes_mtime_over_filename_order() {
    let dir = TempDir::new("mtime-order");
    // Higher stamp is deliberately older to verify mtime takes precedence.
    let older_high_stamp = dump_file_name(999);
    let newer_low_stamp = dump_file_name(1);
    dir.write_with_mtime(&older_high_stamp, &[1; 32], 100);
    dir.write_with_mtime(&newer_low_stamp, &[2; 32], 200);

    let removed = prune(dir.path(), 1, u64::MAX).expect("prune by mtime");
    assert_eq!(removed, 1);
    assert_eq!(remaining_names(dir.path()), vec![newer_low_stamp]);
}

#[test]
fn prune_tolerates_corrupt_empty_non_prefix_and_subdirs() {
    let dir = TempDir::new("tolerance");
    // Corrupt binary payload and empty payload with arbitrary `.dmp` names.
    dir.write_with_mtime("arbitrary-corrupt.dmp", &[0xFF, 0x00, 0x13, 0x37], 10);
    dir.write_with_mtime("empty.dmp", &[], 20);
    dir.write_with_mtime(&dump_file_name(5), b"not-a-valid-header", 30);

    // Non-matching files and a directory ending in `.dmp` must be ignored.
    dir.write_with_mtime("crash-5.txt", b"report", 1);
    dir.write_with_mtime("crash-5.dmp.bak", b"backup", 2);
    dir.write_with_mtime("CRASH-5.DMP", b"uppercase-ext", 3);
    fs::create_dir(dir.path().join("nested.dmp")).expect("create .dmp subdir");

    let removed = prune(dir.path(), 1, u64::MAX).expect("prune tolerant dir");
    assert_eq!(removed, 2);
    assert_eq!(
        remaining_names(dir.path()),
        vec![
            "CRASH-5.DMP".to_string(),
            "crash-5.dmp".to_string(),
            "crash-5.dmp.bak".to_string(),
            "crash-5.txt".to_string(),
            "nested.dmp".to_string(),
        ]
    );
}

#[test]
fn prune_enforces_exact_boundaries_and_zero_limits() {
    let dir = TempDir::new("boundaries");
    let d1 = dump_file_name(1);
    let d2 = dump_file_name(2);
    let d3 = dump_file_name(3);
    dir.write_with_mtime(&d1, &[1; 10], 10);
    dir.write_with_mtime(&d2, &[2; 20], 20);
    dir.write_with_mtime(&d3, &[3; 30], 30);

    // Exact match on both count and total bytes removes nothing.
    assert_eq!(prune(dir.path(), 3, 60).expect("exact boundary"), 0);
    assert_eq!(remaining_names(dir.path()).len(), 3);

    // Byte limit tighter than count removes oldest until total <= 50.
    assert_eq!(prune(dir.path(), 3, 50).expect("byte limit tighter"), 1);
    assert_eq!(remaining_names(dir.path()), vec![d2.clone(), d3.clone()]);

    // Zero byte limit removes all non-empty dumps even when count fits.
    assert_eq!(prune(dir.path(), 10, 0).expect("zero byte limit"), 2);
    assert!(remaining_names(dir.path()).is_empty());

    // Zero byte limit retains a single zero-byte file when count fits.
    let empty = dump_file_name(4);
    dir.write_with_mtime(&empty, &[], 40);
    assert_eq!(prune(dir.path(), 1, 0).expect("empty fits zero bytes"), 0);
    assert_eq!(remaining_names(dir.path()), vec![empty]);

    // Zero keep_files removes even zero-byte dumps.
    assert_eq!(prune(dir.path(), 0, u64::MAX).expect("zero keep_files"), 1);
    assert!(remaining_names(dir.path()).is_empty());
}

#[test]
fn prune_handles_missing_dir_and_non_dir_path() {
    let root = TempDir::new("errors");
    assert_eq!(
        prune(&root.path().join("absent"), 0, 0).expect("absent dir"),
        0
    );

    let file_path = root.write_with_mtime("not-a-dir.dmp", b"bytes", 10);
    assert!(
        prune(&file_path, 0, 0).is_err(),
        "pruning a regular file path must return io::Error"
    );
}
