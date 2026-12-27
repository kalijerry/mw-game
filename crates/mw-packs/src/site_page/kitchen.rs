//! 灶台页面：装炊具、往料仓放食材、备料、按类做菜。成菜从出货盘的取出按钮拿走。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_diet::{
    cookware, is_later_dish, parts, prep_inputs, preserved_index, KitchenSnapshot, KitchenView,
    KITCHEN_SITES_ID, PREPS,
};
use mw_runtime::{BlockPos, Coord, World};
use std::borrow::Cow;
use std::collections::BTreeSet;

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<KitchenSnapshot>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn act(key: String, op: &str, args: &str) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: KITCHEN_SITES_ID.into(),
        op: op.to_owned().into(),
        args: args.to_owned().into(),
    }
}

/// 放入按钮由客户端走工厂的放入命令：从背包扣一件交给站点。
fn put(item: &str) -> SiteAction {
    SiteAction {
        key: format!("put:{item}:1").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 一页最多给几个做菜按钮，再多就排不下屏幕了。
const COOK_BUTTONS: usize = 8;

fn page(v: &KitchenView) -> SitePage {
    let mut rows: Vec<(Cow<'static, str>, SiteValue)> = Vec::new();
    let kinds = v.kinds();
    let idx = if kinds.is_empty() {
        0
    } else {
        usize::from(v.kind) % kinds.len()
    };
    if let Some(kind) = kinds.get(idx) {
        rows.push((
            "kitchen_menu".into(),
            SiteValue::Key(format!("dish_{kind}").into()),
        ));
        rows.push((
            "kitchen_page".into(),
            SiteValue::Text(format!("{} / {}", idx + 1, kinds.len())),
        ));
    }
    for (item, n) in &v.pantry {
        rows.push((
            format!("pantry:{item}").into(),
            SiteValue::Text(n.to_string()),
        ));
    }
    let dishes = v.dishes();
    let later_count = dishes.iter().filter(|(d, _)| is_later_dish(d)).count();
    let ready_dishes: Vec<_> = dishes.iter().filter(|d| v.ready(d.1)).collect();
    if !dishes.is_empty() {
        rows.push((
            "kitchen_ready".into(),
            SiteValue::Text(format!("{} / {}", ready_dishes.len(), dishes.len())),
        ));
        if later_count > 0 {
            rows.push((
                "kitchen_later".into(),
                SiteValue::Text(later_count.to_string()),
            ));
        }
    }
    for (dish, need) in &dishes {
        let list: Vec<String> = parts(need).map(|(i, n)| format!("{i}:{n}")).collect();
        rows.push((
            format!("recipe:{dish}").into(),
            SiteValue::Text(list.join(",")),
        ));
    }
    for ware in &v.cookware {
        rows.push(("kitchen_ware".into(), SiteValue::Item(ware.clone())));
    }
    let mut actions = Vec::new();
    if kinds.len() > 1 {
        actions.push(act("kitchen_kind".into(), "kind", ""));
        actions.push(act("kitchen_back".into(), "back", ""));
    }
    for (dish, _) in ready_dishes.into_iter().take(COOK_BUTTONS) {
        actions.push(act(format!("cook:{dish}"), "cook", dish));
    }
    let mut wanted: BTreeSet<&str> = dishes
        .iter()
        .flat_map(|d| parts(d.1).map(|p| p.0))
        .collect();
    // 备料可能连着两步（鲜奶、奶油、黄油），倒着找一遍原料。
    for &(made, raw, n, _) in PREPS.iter().rev() {
        // 熏晒腌是成品，不是哪道菜的料，也要列出来。
        if wanted.contains(made) || preserved_index(made).is_some() {
            wanted.extend(prep_inputs(made, raw, n).into_iter().map(|p| p.0));
        }
    }
    for &(made, raw, n, _) in v.preps() {
        let stocked = prep_inputs(made, raw, n)
            .iter()
            .all(|(item, n)| v.pantry.get(*item).is_some_and(|h| h >= n));
        if (wanted.contains(made) || preserved_index(made).is_some()) && stocked {
            actions.push(act(format!("prep:{made}"), "prep", made));
        }
    }
    // 放入按钮很多，客户端只留背包里有的。
    let missing = cookware().filter(|w| !v.cookware.contains(*w));
    actions.extend(wanted.into_iter().chain(missing).map(put));
    if !v.pantry.is_empty() {
        actions.push(act("kitchen_empty".into(), "empty", ""));
    }
    if !v.cookware.is_empty() {
        actions.push(act("kitchen_strip".into(), "strip", ""));
    }
    SitePage {
        kind: "kitchen".into(),
        rows,
        actions,
    }
}
