//! 把内置语言表拼成一份：主表 `lang/<语言>.txt` 加按主题分的 `lang/<语言>/*.txt`。
//! 新词条写主题文件，几条线同时加内容就不会改到同一个文件。

use std::{env, fs, path::PathBuf};

const LOCALES: [&str; 2] = ["zh_cn", "en_us"];

fn main() {
    // 服务端和回放器不带语言资源，也就不要求资源目录在场。
    if env::var_os("CARGO_FEATURE_CLIENT_I18N").is_none() {
        return;
    }
    let lang = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo 提供"))
        .join("../../assets/packs/default/lang");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo 提供"));
    // 目录也要盯着：主题目录是后来才建的，新建时要能触发重拼。
    println!("cargo:rerun-if-changed={}", lang.display());
    for locale in LOCALES {
        let mut paths = vec![lang.join(format!("{locale}.txt"))];
        let topics = lang.join(locale);
        if topics.is_dir() {
            let mut found: Vec<PathBuf> = fs::read_dir(&topics)
                .expect("能列目录")
                .map(|entry| entry.expect("能列目录").path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
                .collect();
            found.sort();
            paths.extend(found);
        }
        let mut all = String::new();
        for path in paths {
            all.push_str(&fs::read_to_string(&path).expect("语言表是 UTF-8"));
            if !all.ends_with('\n') {
                all.push('\n');
            }
        }
        fs::write(out.join(format!("{locale}.txt")), all).expect("能写 OUT_DIR");
    }
}
