//! 扩展主题清单与尾追加去重入口。
//!
//! 后续建筑或扩展主题统一登记在 [`EXT_THEMES`]，并经 [`mw_items::Catalog::append_missing`]
//! 幂等尾追加，避免与可选玩法包共用物品键时触发重复键错误，也不再膨胀 `themes.rs`。

use mw_items::{Catalog, DataError};

use crate::themes::{self, THEMES};

/// 尾追加的建筑/扩展主题列表。元素为 `(主题名, JSON 全文)`，按声明顺序经
/// [`Catalog::append_missing`] 追加；后续子单新增主题直接接在末尾。
pub const EXT_THEMES: &[(&str, &str)] = &[
    (
        "building_colors16",
        include_str!("../data/themes/building_colors16.json"),
    ),
    (
        "base_ecology",
        include_str!("../data/themes/base_ecology.json"),
    ),
    crate::concrete::THEME,
];

/// 依次按去重策略追加分组的工具与混凝土之前的旧扩展主题。
///
/// 整组已齐全时跳过整个文件以沿用原包配方；若组内存在任意缺失键，则走
/// [`Catalog::append_missing`] 仅补齐缺失物品与配方，避免部分重名导致加载失败。
pub(crate) fn append_legacy_tool_tail(catalog: &mut Catalog) -> Result<(), DataError> {
    for (name, data) in THEMES {
        let Some(keys) = themes::tool_group(name) else {
            continue;
        };
        if !keys.iter().all(|key| catalog.has_item(key)) {
            catalog.append_missing(data, data)?;
        }
    }
    for (name, data) in EXT_THEMES {
        // 混凝土由宿主在旧物品（含版本条目与刷怪蛋）之后追加。
        if *name != crate::concrete::THEME.0 {
            catalog.append_missing(data, data)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{append_items, append_tool_tail};

    #[test]
    fn partial_shared_keys_do_not_fail_append_tool_tail() {
        // 模拟可选玩法包已先登记部分与底座主题重名的物品键。
        let shared = r#"{"items":[
            {"key":"hay_bale","name":"干草捆","category":"block"},
            {"key":"terracotta_red","name":"红陶瓦","category":"block"},
            {"key":"dye_magenta","name":"品红染料","category":"material"},
            {"key":"dye_cyan","name":"青染料","category":"material"},
            {"key":"dye_lime","name":"黄绿染料","category":"material"},
            {"key":"brick","name":"砖","category":"material"},
            {"key":"polished_stone","name":"磨光石","category":"block"},
            {"key":"glow_block","name":"辉光块","category":"block"},
            {"key":"sponge","name":"海绵","category":"block"},
            {"key":"wet_sponge","name":"湿海绵","category":"block"}
        ]}"#;
        let mut catalog = Catalog::default();
        append_items(&mut catalog).unwrap();
        catalog.append(shared, r#"{"recipes":[]}"#).unwrap();
        let hay_before = catalog
            .item_keys()
            .position(|k| k == "hay_bale")
            .expect("hay_bale pre-registered");
        let terracotta_before = catalog
            .item_keys()
            .position(|k| k == "terracotta_red")
            .expect("terracotta_red pre-registered");

        append_tool_tail(&mut catalog).unwrap();
        append_tool_tail(&mut catalog).unwrap();

        let (items, _) = catalog.build().unwrap();
        assert_eq!(
            items.id("hay_bale").map(|id| id.0 as usize),
            Some(hay_before)
        );
        assert_eq!(
            items.id("terracotta_red").map(|id| id.0 as usize),
            Some(terracotta_before)
        );
        // 同主题其余缺失条目仍被正常尾追加。
        assert!(items.id("fire_starter").is_some());
        assert!(items.id("straw_bed").is_some());
        assert!(items.id("cake").is_some());
        assert!(items.id("mud_block").is_some());
    }
}
