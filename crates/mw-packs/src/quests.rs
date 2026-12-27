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

/// 站点按钮对应的任务信号，以及页面上现有的累计数。按钮按下前后各取一次，数变多才算成功。
///
/// 认环境祭台的仪式、温室的杂交合成和调温调湿，以及温室、农场设备的施肥浇水；
/// 其他按钮和其他位置返回 `None`。
pub fn press_tally(
    world: &mw_runtime::World,
    pos: [mw_runtime::Coord; 3],
    button: &str,
) -> Option<(String, u64)> {
    let page = crate::describe_site(world, pos)?;
    let supplied = match button {
        "fertilize" => Some(("farm:fertilize", "farm_fertilizer")),
        "irrigate" => Some(("farm:water", "farm_water_micro")),
        "water" => Some(("farm:water", "farm_water")),
        _ => None,
    };
    if let Some((signal, row)) = supplied {
        return Some((signal.to_owned(), number(&page, row)?));
    }
    if page.kind.starts_with("greenhouse_") {
        let (signal, count) = match button {
            "breed" => ("farm:breed", seeds(&page)?),
            "synth" => ("farm:synth", seeds(&page)?),
            "warmer" => ("farm:shift_temp", shift(&page, 0, 1)?),
            "cooler" => ("farm:shift_temp", shift(&page, 0, -1)?),
            "wetter" => ("farm:shift_humid", shift(&page, 1, 1)?),
            "drier" => ("farm:shift_humid", shift(&page, 1, -1)?),
            _ => return None,
        };
        return Some((signal.to_owned(), count));
    }
    let ritual = button.strip_prefix("rite_")?;
    let count = number(&page, "altar_done")?;
    // 引水仪式的按钮键是 irrigate，任务里按它的效果叫 wet。
    let ritual = if ritual == "irrigate" { "wet" } else { ritual };
    Some((format!("magic:rite_{ritual}"), count))
}

/// 温室现在的温度（`axis` 为 0）或湿度（1）偏移，按按钮方向取正，垫高到非负好比较。
fn shift(page: &crate::SitePage, axis: usize, dir: i64) -> Option<u64> {
    match &page.rows.iter().find(|(key, _)| key == "farm_shift")?.1 {
        crate::SiteValue::Text(text) => {
            let value: i64 = text.split(" / ").nth(axis)?.parse().ok()?;
            u64::try_from(100 + value * dir).ok()
        }
        _ => None,
    }
}

fn number(page: &crate::SitePage, row: &str) -> Option<u64> {
    match &page.rows.iter().find(|(key, _)| key == row)?.1 {
        crate::SiteValue::Text(text) => text.parse().ok(),
        _ => None,
    }
}

/// 温室种子库里的总粒数。
fn seeds(page: &crate::SitePage) -> Option<u64> {
    match &page.rows.iter().find(|(key, _)| key == "farm_seeds")?.1 {
        crate::SiteValue::Text(text) => Some(
            (text.split('，'))
                .filter_map(|s| s.rsplit_once('×')?.1.parse::<u64>().ok())
                .sum(),
        ),
        _ => Some(0),
    }
}

/// 不走按钮、直接放进站点的东西：废城工程单交齐、温室存进种子或装上模块、灶台装上炊具各记一次。
/// `item` 是放进去的物品键。
pub fn hand_tally(
    world: &mw_runtime::World,
    pos: [mw_runtime::Coord; 3],
    item: &str,
) -> Option<(String, u64)> {
    let page = crate::describe_site(world, pos)?;
    if page.kind == "kitchen" && item.starts_with("cookware_") {
        let on = page.rows.iter().any(|(row, value)| {
            row == "kitchen_ware" && matches!(value, crate::SiteValue::Item(k) if k.ends_with(item))
        });
        return Some((format!("kitchen:ware/{item}"), u64::from(on)));
    }
    if page.kind.starts_with("greenhouse_") {
        if !item.contains("greenhouse_module") {
            return Some(("farm:seed_bank".to_owned(), seeds(&page)?));
        }
        // 页面不单列增产模块，装上以后才有拆下的按钮。
        let harvest = page.actions.iter().any(|a| a.key == "remove_harvest");
        let count = number(&page, "farm_growth_modules")? + u64::from(harvest);
        return Some(("farm:gh_module".to_owned(), count));
    }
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
