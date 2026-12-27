//! 灶台做的菜和现场备料：取自灶台实际用的菜单、备料表和炊具表。

use std::collections::BTreeSet;

use mw_diet::{menu::menu, PROVIDES};
use mw_items::source::Way;
use mw_mod_diet::{prep_inputs, PREPS, STOVE_BLOCK};

use super::Book;

fn bare(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 会这道工序、本局也有的第一件炊具。
fn cookware(b: &Book<'_>, process: &str) -> Option<&'static str> {
    PROVIDES
        .iter()
        .filter(|(_, ps)| ps.contains(&process))
        .map(|(id, _)| bare(id))
        .find(|id| b.items.id(id).is_some())
}

pub(super) fn add(b: &mut Book<'_>) {
    let stove = bare(STOVE_BLOCK);
    for (dish, (_, need)) in menu() {
        let wares: Option<BTreeSet<_>> = need.processes.iter().map(|p| cookware(b, p)).collect();
        let Some(wares) = wares else {
            continue;
        };
        let mut needs: Vec<&str> = need
            .items
            .iter()
            .flat_map(|(id, n)| (0..*n).map(move |_| bare(id)))
            .collect();
        needs.push(stove);
        needs.extend(wares);
        b.add(bare(dish), Way::Plant, &needs, "kitchen");
    }
    for &(made, raw, n, process) in PREPS {
        let Some(ware) = cookware(b, process) else {
            continue;
        };
        let mut needs: Vec<&str> = prep_inputs(made, raw, n)
            .into_iter()
            .flat_map(|(item, n)| (0..n).map(move |_| item))
            .collect();
        needs.extend([stove, ware]);
        b.add(made, Way::Plant, &needs, "prep");
    }
}
