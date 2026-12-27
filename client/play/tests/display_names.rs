//! 玩家看得到的名字都要有中文：物品名，和机器窗口、配方页里点到的每一种流体。
//! 漏了的话界面上会直接露出 `hp_steam`、`chest_t1` 这样的内部键。

use mw_play::i18n;

fn translated(text: &str) -> bool {
    !text.is_ascii()
}

#[test]
fn every_fluid_has_a_name_in_both_languages() {
    // 名单是一个字符串数组，引号之间的就是键。
    let list = include_str!("../../../crates/mw-content/data/fluids.json");
    let fluids: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    assert!(fluids.contains(&"water"));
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
        let missing: Vec<&&str> = fluids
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
