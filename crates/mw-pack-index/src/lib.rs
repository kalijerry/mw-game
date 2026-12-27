//! 读材质包的方块表和图标表：主表加按条目分的小文件，汇总成一份 JSON 文本。
//!
//! 主表是 `blocks.json` 和 `models/icons.json`；小文件放在 `blocks/`、`models/icons/`，一条一个，
//! 几条线同时加内容时不会改到同一处。读默认包或任意材质包都走这里，不要直接读主表。

use std::{fs, io, path::Path};

use serde_json::{Map, Value};

/// `dir` 这个包的方块表，写法同 `blocks.json`：`{"blocks": {键: 外观}}`。
///
/// # Errors
/// 主表和小文件目录都没有、读不了，或某份不是合法 JSON、同一个键登记了两次。
pub fn blocks_json(dir: &Path) -> io::Result<String> {
    merged(dir, "blocks.json", "blocks", |root, part| {
        let table = root
            .entry("blocks")
            .or_insert_with(|| Value::Object(Map::new()));
        let (Some(table), Value::Object(part)) = (table.as_object_mut(), part) else {
            return Err("要写成 {键: 外观}".into());
        };
        for (key, look) in part {
            if table.insert(key.clone(), look).is_some() {
                return Err(format!("{key} 重复登记"));
            }
        }
        Ok(())
    })
}

/// `dir` 这个包的图标表，写法同 `models/icons.json`：`{"icons": [{"key", "texture"}]}`，按键排序。
///
/// # Errors
/// 同 [`blocks_json`]。
pub fn icons_json(dir: &Path) -> io::Result<String> {
    merged(dir, "models/icons.json", "models/icons", |root, part| {
        let list = root
            .entry("icons")
            .or_insert_with(|| Value::Array(Vec::new()));
        let Some(list) = list.as_array_mut() else {
            return Err("icons 要是数组".into());
        };
        let key = part["key"].as_str().ok_or("缺少 key")?.to_owned();
        match list.binary_search_by(|i| i["key"].as_str().cmp(&Some(key.as_str()))) {
            Ok(_) => Err(format!("{key} 重复登记")),
            Err(at) => {
                list.insert(at, part);
                Ok(())
            }
        }
    })
}

/// 没有小文件时原样返回主表。
fn merged(
    dir: &Path,
    main: &str,
    parts: &str,
    mut add: impl FnMut(&mut Map<String, Value>, Value) -> Result<(), String>,
) -> io::Result<String> {
    let mut files = match fs::read_dir(dir.join(parts)) {
        Ok(entries) => entries
            .map(|e| Ok(e?.path()))
            .collect::<io::Result<Vec<_>>>()?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    files.retain(|f| f.extension().is_some_and(|x| x == "json"));
    if files.is_empty() {
        return fs::read_to_string(dir.join(main));
    }
    files.sort();
    let bad = |file: &Path, why: String| {
        let text = format!("{}：{why}", file.display());
        io::Error::new(io::ErrorKind::InvalidData, text)
    };
    let parse = |file: &Path, text: &str| {
        serde_json::from_str::<Value>(text).map_err(|e| bad(file, e.to_string()))
    };
    let mut root = match fs::read_to_string(dir.join(main)) {
        Ok(text) => match parse(&dir.join(main), &text)? {
            Value::Object(root) => root,
            _ => return Err(bad(&dir.join(main), "要是对象".into())),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e),
    };
    for file in files {
        let part = parse(&file, &fs::read_to_string(&file)?)?;
        add(&mut root, part).map_err(|why| bad(&file, why))?;
    }
    // 带缩进输出，和主表一样：有些用例按文本找条目。
    Ok(format!("{:#}", Value::Object(root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_files_join_the_main_table() {
        let dir = std::env::temp_dir().join(format!("mw-pack-index-{}", std::process::id()));
        fs::create_dir_all(dir.join("models/icons")).unwrap();
        let main = r#"{"cell":16,"icons":[{"key":"a"},{"key":"c"}]}"#;
        fs::write(dir.join("models/icons.json"), main).unwrap();
        assert_eq!(icons_json(&dir).unwrap(), main);
        fs::write(dir.join("models/icons/b.json"), r#"{"key":"b"}"#).unwrap();
        let all: Value = serde_json::from_str(&icons_json(&dir).unwrap()).unwrap();
        let keys: Vec<_> = all["icons"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| &i["key"])
            .collect();
        assert_eq!(keys, ["a", "b", "c"]);
        // 有的检查按行找条目，排版要和主表一致。
        assert!(icons_json(&dir).unwrap().contains("\n      \"key\": \"b\""));
        fs::write(dir.join("models/icons/a.json"), r#"{"key":"a"}"#).unwrap();
        assert!(icons_json(&dir)
            .unwrap_err()
            .to_string()
            .contains("a 重复登记"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
