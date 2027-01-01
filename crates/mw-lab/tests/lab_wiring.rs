//! `mw-lab` 注册清单与会话状态机的跨模块接线与不变量测试。

use mw_lab::{Experiment, Session, EXPERIMENTS};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const MULTI: &[Experiment] = &[
    Experiment {
        id: "alpha-mode",
        title: "甲方案",
        summary: "测试用甲方案",
    },
    Experiment {
        id: "beta-mode",
        title: "乙方案",
        summary: "测试用乙方案",
    },
    Experiment {
        id: "gamma-mode",
        title: "丙方案",
        summary: "测试用丙方案",
    },
];

struct TempLabDir {
    path: PathBuf,
}

impl TempLabDir {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("mw-lab-wiring-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempLabDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn read_enabled_lines(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("lab-enabled.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn registered_experiments_have_valid_unique_metadata() {
    assert!(!EXPERIMENTS.is_empty());
    let mut seen = BTreeSet::new();
    for exp in EXPERIMENTS {
        assert!(!exp.id.is_empty(), "实验编号不能为空");
        assert!(!exp.title.is_empty(), "实验标题不能为空: {}", exp.id);
        assert!(!exp.summary.is_empty(), "实验说明不能为空: {}", exp.id);
        assert!(
            exp.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "实验编号包含非法字符: {}",
            exp.id
        );
        assert!(seen.insert(exp.id), "实验编号重复: {}", exp.id);
    }

    let dir = TempLabDir::new("registered");
    let mut session = Session::start(dir.path(), EXPERIMENTS, false).unwrap();
    assert_eq!(session.known(), EXPERIMENTS);
    let first = EXPERIMENTS[0].id;
    assert!(session.set(first, true).unwrap());
    assert!(session.chosen(first));
    assert!(session.active(first));
    session.healthy().unwrap();
}

#[test]
fn start_creates_nested_dir_and_leaves_no_armed_marker_when_empty() {
    let root = TempLabDir::new("nested");
    let nested = root.path().join("a").join("b");
    assert!(!nested.exists());

    let session = Session::start(&nested, MULTI, false).unwrap();
    assert!(nested.is_dir());
    assert!(!session.tripped());
    assert!(!session.forced_off());
    assert!(!nested.join("lab-armed").exists());
    assert!(read_enabled_lines(&nested).is_empty());

    // healthy 在未布防时可重复调用且幂等。
    session.healthy().unwrap();
    session.healthy().unwrap();
}

#[test]
fn start_filters_unknown_blank_whitespace_and_duplicate_entries() {
    let dir = TempLabDir::new("filter");
    fs::create_dir_all(dir.path()).unwrap();
    fs::write(
        dir.path().join("lab-enabled.txt"),
        "\n  gamma-mode  \nunknown-id\nalpha-mode\n\ngamma-mode\n",
    )
    .unwrap();

    let session = Session::start(dir.path(), MULTI, false).unwrap();
    assert!(session.active("alpha-mode"));
    assert!(!session.active("beta-mode"));
    assert!(session.active("gamma-mode"));
    assert!(!session.chosen("unknown-id"));
    assert!(!session.active("unknown-id"));
    assert!(dir.path().join("lab-armed").exists());

    // 写入排序结果应是确定性的字典序，且去重、不含未知项。
    let mut session = session;
    assert!(session.set("beta-mode", true).unwrap());
    assert_eq!(
        read_enabled_lines(dir.path()),
        vec!["alpha-mode", "beta-mode", "gamma-mode"]
    );
    assert!(session.set("beta-mode", false).unwrap());
    assert_eq!(
        read_enabled_lines(dir.path()),
        vec!["alpha-mode", "gamma-mode"]
    );
}

#[test]
fn invalid_utf8_and_file_path_are_rejected_on_start() {
    let dir = TempLabDir::new("invalid-utf8");
    fs::create_dir_all(dir.path()).unwrap();
    fs::write(dir.path().join("lab-enabled.txt"), [0xff, 0xfe, 0x80]).unwrap();
    let err = Session::start(dir.path(), MULTI, false).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);

    let file_dir = TempLabDir::new("file-as-dir");
    fs::write(file_dir.path(), "not a directory").unwrap();
    assert!(Session::start(file_dir.path(), MULTI, false).is_err());
    let _ = fs::remove_file(file_dir.path());
}

#[test]
fn unknown_id_is_rejected_without_arming_or_recording_failure() {
    let dir = TempLabDir::new("unknown-id");
    let mut session = Session::start(dir.path(), MULTI, false).unwrap();

    assert!(!session.set("non-existent", true).unwrap());
    assert!(!session.set("non-existent", false).unwrap());
    assert!(!session.chosen("non-existent"));
    assert!(!session.active("non-existent"));
    assert!(!dir.path().join("lab-armed").exists());

    session.fail("non-existent", "ignored");
    assert_eq!(session.failure("non-existent"), None);
}

#[test]
fn fail_isolates_single_experiment_replaces_reason_and_clears_on_reenable() {
    let dir = TempLabDir::new("fail-isolate");
    let mut session = Session::start(dir.path(), MULTI, false).unwrap();
    assert!(session.set("alpha-mode", true).unwrap());
    assert!(session.set("beta-mode", true).unwrap());

    session.fail("alpha-mode", "第一次错误");
    assert!(!session.active("alpha-mode"));
    assert!(session.chosen("alpha-mode"));
    assert_eq!(session.failure("alpha-mode"), Some("第一次错误"));
    assert!(session.active("beta-mode"));
    assert_eq!(session.failure("beta-mode"), None);

    // 同一实验再次失败时覆盖原因，不保留旧值。
    session.fail("alpha-mode", "第二次错误");
    assert_eq!(session.failure("alpha-mode"), Some("第二次错误"));

    // 重新启用该实验会清除本次失败标记并恢复生效。
    assert!(session.set("alpha-mode", true).unwrap());
    assert!(session.active("alpha-mode"));
    assert_eq!(session.failure("alpha-mode"), None);
    session.healthy().unwrap();
}

#[test]
fn forced_off_set_persists_choice_without_arming_or_activating() {
    let dir = TempLabDir::new("forced-off-set");
    let mut session = Session::start(dir.path(), MULTI, true).unwrap();
    assert!(session.forced_off());
    assert!(session.set("beta-mode", true).unwrap());

    assert!(session.chosen("beta-mode"));
    assert!(!session.active("beta-mode"));
    assert!(!dir.path().join("lab-armed").exists());
    assert_eq!(read_enabled_lines(dir.path()), vec!["beta-mode"]);

    // 下次正常启动应生效并布防。
    let next = Session::start(dir.path(), MULTI, false).unwrap();
    assert!(!next.tripped());
    assert!(next.active("beta-mode"));
    assert!(dir.path().join("lab-armed").exists());
    next.healthy().unwrap();
}

#[test]
fn tripped_recovery_clears_enabled_file_and_armed_marker() {
    let dir = TempLabDir::new("tripped-clean");
    let mut first = Session::start(dir.path(), MULTI, false).unwrap();
    assert!(first.set("alpha-mode", true).unwrap());
    assert!(first.set("gamma-mode", true).unwrap());
    assert!(dir.path().join("lab-armed").exists());
    drop(first);

    // 未调用 healthy 模拟崩溃：下次启动应全部关闭并清理两个标记文件。
    let recovered = Session::start(dir.path(), MULTI, false).unwrap();
    assert!(recovered.tripped());
    assert!(!recovered.chosen("alpha-mode"));
    assert!(!recovered.chosen("gamma-mode"));
    assert!(!recovered.active("alpha-mode"));
    assert!(!recovered.active("gamma-mode"));
    assert!(!dir.path().join("lab-armed").exists());
    assert!(read_enabled_lines(dir.path()).is_empty());

    // 再下次正常启动不再处于 tripped 状态。
    let clean = Session::start(dir.path(), MULTI, false).unwrap();
    assert!(!clean.tripped());
    assert!(!dir.path().join("lab-armed").exists());
}
