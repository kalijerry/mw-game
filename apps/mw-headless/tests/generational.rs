//! 无窗口运行器读取与保存代文件布局存档的回归测试。

use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_mw-headless")
}

fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut map = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        map.insert(name, fs::read(entry.path()).unwrap());
    }
    map
}

#[test]
fn headless_reads_generational_save_readonly_and_batches_writes() {
    let dir = std::env::temp_dir().join(format!("mw-hl-gen-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let _store = DirStore::create_generational(
        &dir,
        &Registry::new(),
        WorldMeta {
            seed: 19,
            ..Default::default()
        },
    )
    .unwrap();
    drop(_store);

    // 预置残留临时文件，验证只读打开（无 --save）绝不修改目录。
    fs::write(dir.join("save.99.manifest.tmp"), b"half").unwrap();
    let before = snapshot(&dir);

    let out = Command::new(bin())
        .args(["--load", dir.to_str().unwrap(), "--steps", "2"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "只读加载失败：{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("seed=19"), "{stdout}");
    assert_eq!(snapshot(&dir), before, "无 --save 时不得修改存档目录");

    // 写回代文件存档时应收敛为单次提交（代号仅 +1）。
    let gen_before = DirStore::open_readonly(&dir, &Registry::new())
        .unwrap()
        .generation()
        .unwrap();
    let out = Command::new(bin())
        .args([
            "--load",
            dir.to_str().unwrap(),
            "--save",
            dir.to_str().unwrap(),
            "--steps",
            "5",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "写回失败：{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let gen_after = DirStore::open_readonly(&dir, &Registry::new())
        .unwrap()
        .generation()
        .unwrap();
    assert_eq!(gen_after, gen_before + 1);
    let _ = fs::remove_dir_all(&dir);
}
