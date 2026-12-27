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

/// 站点按钮对应的任务信号，以及页面上现有的成功次数。按钮按下前后各取一次，次数变多才算成功。
///
/// 目前只有环境祭台的仪式按钮；其他按钮和其他位置返回 `None`。
pub fn press_tally(
    world: &mw_runtime::World,
    pos: [mw_runtime::Coord; 3],
    button: &str,
) -> Option<(String, u64)> {
    let ritual = button.strip_prefix("rite_")?;
    let page = crate::describe_site(world, pos)?;
    let done = page.rows.iter().find(|(row, _)| row == "altar_done")?;
    let crate::SiteValue::Text(count) = &done.1 else {
        return None;
    };
    // 引水仪式的按钮键是 irrigate，任务里按它的效果叫 wet。
    let ritual = if ritual == "irrigate" { "wet" } else { ritual };
    Some((format!("magic:rite_{ritual}"), count.parse().ok()?))
}

/// 废城工程单的任务信号和 `pos` 处站点的现状：单子交齐为 1，没交齐为 0。放入材料前后各取一次。
pub fn order_tally(
    world: &mw_runtime::World,
    pos: [mw_runtime::Coord; 3],
) -> Option<(String, u64)> {
    let page = crate::describe_site(world, pos)?;
    if !matches!(&*page.kind, "exp_depot" | "exp_pump") {
        return None;
    }
    let lines = page
        .rows
        .iter()
        .filter(|(row, _)| row.starts_with("exp_need_"));
    let done = lines.clone().count() > 0
        && lines.into_iter().all(|(_, value)| match value {
            crate::SiteValue::Text(text) => text.split_once(" / ").is_some_and(|(a, b)| a == b),
            _ => false,
        });
    Some(("expedition:order_done".to_owned(), u64::from(done)))
}
