//! 自动存档写不进盘时，本地宿主要报出来。
use mw_local_host::{HostConfig, LocalHost, Problem};
use std::fs;
use std::time::{Duration, Instant};

#[test]
fn an_autosave_write_failure_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 2026).unwrap();
    let host = LocalHost::open(HostConfig {
        autosave: Duration::from_secs(1),
        ..HostConfig::new(&dir)
    })
    .unwrap();
    let newest = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            let number = name.strip_prefix("save.")?.strip_suffix(".manifest")?;
            number.parse::<u64>().ok()
        })
        .max()
        .expect("新世界应当有清单");
    // 在后面几代的清单路径预置同名目录，任何权限下提交改名都会失败。
    for n in newest + 1..=newest + 50 {
        let _ = fs::create_dir(dir.join(format!("save.{n}.manifest")));
    }
    let deadline = Instant::now() + Duration::from_secs(60);
    while !host
        .take_problems()
        .iter()
        .any(|p| matches!(p, Problem::Save(_)))
    {
        assert!(Instant::now() < deadline, "没有报告存档失败");
        std::thread::sleep(Duration::from_millis(50));
    }
}
