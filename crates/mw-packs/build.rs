//! 把 `data/quests/<包>/*.json` 和各版本的 `data/editions/<版本>/quests/*.json` 收进二进制。
//! 加章节只新增文件，不改任何清单。

use std::{env, fs, path::PathBuf};

fn main() {
    edition_quests("light");
    edition_quests("sky");
    let root =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("data/quests");
    println!("cargo:rerun-if-changed=data/quests");
    let mut files = Vec::new();
    for pack in fs::read_dir(&root).into_iter().flatten().flatten() {
        for file in fs::read_dir(pack.path()).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|e| e == "json") {
                let pack = pack.file_name().to_string_lossy().into_owned();
                // 六厅的试炼要交工业件，章节文件按探险分组，随机器包装载。
                let pack = if pack == "base" && file.file_name() == "19-explore-realm.json" {
                    "machine".to_owned()
                } else {
                    pack
                };
                files.push((pack, file.path()));
            }
        }
    }
    // 底座在最前，其余按包名、文件名排序，叠加顺序与机器无关。
    files.sort_by_key(|(pack, path)| (pack != "base", pack.clone(), path.clone()));
    // 拼成一个 JSON 数组，文件内容原样嵌进去，运行时一次读出。
    let rows: Vec<String> = files
        .iter()
        .map(|(pack, path)| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("读不了 {name}：{e}"));
            format!("[{pack:?}, {name:?}, {text}]")
        })
        .collect();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("quests.json");
    if let Err(e) = fs::write(&out, format!("[{}]", rows.join(",\n"))) {
        panic!("写不出 {}：{e}", out.display());
    }
}

/// 某个版本的任务层：按文件名排序，拼成一个 JSON 数组，一个文件一项。
fn edition_quests(edition: &str) {
    let dir = format!("data/editions/{edition}/quests");
    println!("cargo:rerun-if-changed={dir}");
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join(&dir);
    let mut files: Vec<PathBuf> = fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let texts: Vec<String> = files
        .iter()
        .map(|path| {
            fs::read_to_string(path).unwrap_or_else(|e| panic!("读不了 {}：{e}", path.display()))
        })
        .collect();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default())
        .join(format!("{edition}_quests.json"));
    if let Err(e) = fs::write(&out, format!("[{}]", texts.join(",\n"))) {
        panic!("写不出 {}：{e}", out.display());
    }
}
