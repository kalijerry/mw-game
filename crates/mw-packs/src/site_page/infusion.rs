//! 注谐台站点页：台上物品、稳定度、还缺的谐质与配方按钮。物品经背包放入、出货盘取出。
//! 触发失稳停机（`WarpGuard`）时状态显示为 `stalled`，并隐藏 `infuse_*` 按钮直至稳谐恢复。

use super::{SiteAction, SitePage, SiteValue};
use mw_magic::magic_alchemy_stability::InstabilityRisk;
use mw_mod_magic::{recipe_ingredients, stability_of, TableView, INFUSION_RECIPES, TABLE_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, Coord, World};
use std::borrow::Cow;

pub(super) fn describe(sim: &World, pos: [Coord; 3]) -> Option<SitePage> {
    let [x, y, z] = pos;
    let (_, views) = sim.snapshot::<SiteViews<TableView>>()?;
    let halted = crate::magic_warp_view(sim, pos).is_some_and(|w| !w.can_start);
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v, halted))
}

fn action(key: String, op: &'static str, args: &'static str) -> SiteAction {
    let target: &'static str = if op.is_empty() { "" } else { TABLE_ID };
    SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: args.into(),
    }
}

fn add_stability_rows(rows: &mut Vec<(Cow<'static, str>, SiteValue)>, items: &[String]) {
    let mut recipes = INFUSION_RECIPES
        .iter()
        .filter(|r| r.matches_materials(items));
    let recipe = recipes.next().filter(|_| recipes.next().is_none());
    let st = stability_of(items, recipe.map_or(0, |r| r.stability));
    let value = match recipe {
        Some(_) => format!("{} / {}", st.value, st.required),
        None => st.value.to_string(),
    };
    rows.push(("stability".into(), SiteValue::Text(value)));
    if recipe.is_some() {
        // 普通注谐台只要有缺口就拒绝开工。风险分级只用于解释缺口。
        let risk = match InstabilityRisk::from_deficit(st.deficit()) {
            InstabilityRisk::Stable => "infusion_stable",
            InstabilityRisk::Mild => "infusion_mild",
            InstabilityRisk::High => "infusion_high",
            InstabilityRisk::Critical => "infusion_critical",
        };
        rows.push(("infusion_risk".into(), SiteValue::Key(risk.into())));
    }
    if !st.unpaired.is_empty() {
        let seats: Vec<String> = st.unpaired.iter().map(ToString::to_string).collect();
        rows.push((
            "infusion_unpaired".into(),
            SiteValue::Text(seats.join(" · ")),
        ));
        rows.push((
            "infusion_pairing".into(),
            SiteValue::Key("infusion_load_in_pairs".into()),
        ));
    }
}

fn page(view: &TableView, halted: bool) -> SitePage {
    let state = match &view.missing {
        None if halted => "stalled",
        None => "idle",
        Some(_) if view.done => "done",
        Some(_) if view.tank.is_some() => "infusing",
        Some(_) => "no_essence",
    };
    let mut rows: Vec<(Cow<'static, str>, SiteValue)> =
        vec![("table".into(), SiteValue::Key(state.into()))];
    // 普通控制台将前几行放在主页。先给出阵型信息，再列台面材料。
    if view.missing.is_none() {
        add_stability_rows(&mut rows, &view.items);
    }
    for (i, item) in view.items.iter().enumerate() {
        let key = if i == 0 { "center" } else { "pedestal" };
        rows.push((key.into(), SiteValue::Item(item.clone())));
    }
    if let Some(missing) = &view.missing {
        for (e, n) in missing.iter() {
            let value = format!("{} {n}", e.key());
            rows.push(("missing".into(), SiteValue::Text(value)));
        }
    }
    let mut actions = Vec::new();
    if view.missing.is_none() {
        actions.extend(
            recipe_ingredients()
                .iter()
                .map(|item| action(format!("put:{item}:1"), "", "")),
        );
        if !view.items.is_empty() {
            if !halted {
                actions.extend(
                    INFUSION_RECIPES
                        .iter()
                        .map(|r| action(format!("infuse_{}", r.id), "infuse", r.id)),
                );
            }
            actions.push(action("table_clear".to_owned(), "clear", ""));
        }
    }
    SitePage {
        kind: "infusion".into(),
        rows,
        actions,
    }
}
