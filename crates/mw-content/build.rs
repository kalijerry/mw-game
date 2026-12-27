//! 把 `data/topics/*.json` 拼成一份编进库里，新增一个主题文件不用改任何代码。

use std::{env, fs, path::PathBuf};

fn main() {
    let dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo 提供")).join("data/topics");
    println!("cargo:rerun-if-changed=data/topics");
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("data/topics 在仓库里")
        .map(|entry| entry.expect("能列目录").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    let mut all = String::new();
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let name = path.file_name().expect("是文件").to_string_lossy();
        let text = fs::read_to_string(&path).expect("主题文件是 UTF-8");
        all.push_str(&format!("\u{1e}{name}\u{1f}{text}"));
    }
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo 提供")).join("topics.txt");
    fs::write(out, all).expect("能写 OUT_DIR");
}
