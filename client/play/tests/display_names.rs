//! 玩家看得到的名字都要有中文：物品名，和机器窗口、配方页里点到的每一种流体。
//! 漏了的话界面上会直接露出 `hp_steam`、`chest_t1` 这样的内部键。

use mw_play::i18n;
use std::path::Path;

fn translated(text: &str) -> bool {
    !text.is_ascii()
}

/// 主表 `fluids.json` 加上各主题文件里 `fluids` 名单的键。
fn fluid_keys() -> Vec<String> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/mw-content/data");
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    let mut keys = quoted(&read(&data.join("fluids.json")));
    for entry in std::fs::read_dir(data.join("topics")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = read(&path);
        if let Some((_, rest)) = text.split_once("\"fluids\": [") {
            keys.extend(quoted(rest.split_once(']').unwrap().0));
        }
    }
    keys
}

/// 引号之间的就是键。
fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_fluid_has_a_name_in_both_languages() {
    let fluids = fluid_keys();
    assert!(fluids.iter().any(|f| f == "water"));
    assert!(fluids.iter().any(|f| f == "cutting_coolant"));
    for (table, text) in [
        (
            "zh_cn",
            include_str!("../../../assets/packs/default/lang/zh_cn.txt"),
        ),
        (
            "en_us",
            include_str!("../../../assets/packs/default/lang/en_us.txt"),
        ),
    ] {
        let missing: Vec<&String> = fluids
            .iter()
            .filter(|f| !text.contains(&format!("\nplay.fluid.{f} = ")))
            .collect();
        assert!(missing.is_empty(), "{table} 缺流体名：{missing:?}");
    }
}

#[test]
fn every_item_shows_a_chinese_name() {
    let (items, _) = mw_play::default_items().unwrap();
    let missing: Vec<&str> = items
        .ids()
        .map(|id| items.get(id))
        .filter(|def| !translated(&i18n::item_def_name(def)))
        .map(|def| def.key.as_str())
        .collect();
    assert!(
        missing.is_empty(),
        "{} 个物品没有中文名：{missing:?}",
        missing.len()
    );
}
