//! 用独立动态库走一遍碎块接口。无需图形设备，出错时检查整批结果都没有写回。
#![cfg(any(target_os = "linux", windows))]

use mw_graphics::debris::{Body, Collider, Scene};
use std::env::{self, consts};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let name = format!("mw-debris-{}-{}", std::process::id(), stamp.as_nanos());
        let dir = env::temp_dir().join(name);
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn build(&self, missing_step: bool) -> PathBuf {
        let name = if missing_step { "incomplete" } else { "debris" };
        let mut cmd = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
        cmd.args([
            "--crate-type=cdylib",
            "--edition=2021",
            "--crate-name",
            name,
        ])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/debris/fixture.rs"))
        .arg("--out-dir")
        .arg(&self.0);
        if missing_step {
            cmd.args(["--cfg", "missing_step"]);
        }
        assert!(cmd.status().unwrap().success());
        self.0.join(format!(
            "{}{name}{}",
            consts::DLL_PREFIX,
            consts::DLL_SUFFIX
        ))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn body(id: u32) -> Body {
    Body {
        id,
        center: [0., 1., 2.],
        half: 0.25,
        rotation: [0., 0., 0., 1.],
        velocity: [8., 0., 0.],
        spin: [0., 0., 0.],
    }
}

#[test]
fn native_batches_commit_only_on_complete_success() {
    let dir = Scratch::new();
    let incomplete = dir.build(true);
    let lib = dir.build(false);
    // SAFETY: 路径只指向本测试生成的库或不存在的文件。替身导出的符号遵循 v1 布局。
    unsafe {
        assert!(Scene::open(&dir.0.join("absent"), 2).is_err());
        assert!(Scene::open(&incomplete, 2).is_err());
        assert!(Scene::open(&lib, 1).is_err());
    }
    // SAFETY: 保持同一替身库驻留，按其计数函数的实际签名读出释放次数。
    let monitor = unsafe { libloading::Library::new(&lib) }.unwrap();
    let releases = unsafe { monitor.get::<extern "C" fn() -> u32>(b"test_releases\0") }.unwrap();
    let floor = [Collider {
        center: [0., -2., 0.],
        half: [5., 2., 5.],
    }];
    for (index, id) in [2, 3, 4, 5].into_iter().enumerate() {
        // SAFETY: 同一份 v1 替身，句柄归场景所有。
        let mut scene = unsafe { Scene::open(&lib, 2) }.unwrap();
        let before = [body(1), body(id)];
        let mut bodies = before;
        let result = scene.step(1. / 32., &mut bodies, &floor);
        if id == 2 {
            result.unwrap();
            let mut expected = before;
            expected[0].center[0] = 0.25;
            expected[1].center[1] = 0.25;
            assert_eq!(bodies, expected);
        } else {
            assert!(result.is_err());
            assert_eq!(bodies, before);
        }
        drop(scene);
        assert_eq!(releases(), index as u32 + 1);
    }
}
