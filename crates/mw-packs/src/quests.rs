//! 任务书的默认章节：底座和各玩法包各一层，文件放在 `data/quests/<包>/`。
//!
//! `<包>` 是 `base` 或本包的特性名（`machine`、`vault`、`magic`……）。写法见
//! `docs/guides/quest-format.md`。规则类型从这里一并转出，宿主不必另外依赖 `mw-quest`。

pub use mw_quest::*;

const BUNDLE: &str = include_str!(concat!(env!("OUT_DIR"), "/quests.json"));

/// 按叠加顺序返回默认层：底座在前，之后是 `enabled` 认可的玩法包，一包一层。
///
/// 世界自定义层由宿主接在最后，再交给 [`Book::build`]。
pub fn default_layers(enabled: impl Fn(&str) -> bool) -> Result<Vec<Layer>, String> {
    let mut layers: Vec<(String, Layer)> = Vec::new();
    for (pack, file) in Layer::from_bundle(BUNDLE)? {
        if pack != "base" && !enabled(&pack) {
            continue;
        }
        match layers.last_mut() {
            Some((last, layer)) if *last == pack => layer.absorb(file),
            _ => layers.push((pack, file)),
        }
    }
    Ok(layers.into_iter().map(|(_, layer)| layer).collect())
}
