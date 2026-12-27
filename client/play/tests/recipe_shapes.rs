//! 有形状的合成摆法左右翻转也算数：两张配方互为镜像时，后登记的那张永远合不出来。
#![cfg(all(feature = "factory", feature = "vault"))]

use mw_items::{Catalog, ItemId, Kind, Recipe};
use mw_runtime::{resolve_packs, ENGINE_VERSION};
use std::collections::BTreeMap;

#[test]
fn no_shaped_recipe_is_hidden_by_another() {
    let build = || {
        let mut c = Catalog::default();
        mw_sandbox::append_items(&mut c).unwrap();
        c
    };
    let manifests = mw_packs::builtin().manifests();
    let plan = resolve_packs(ENGINE_VERSION, &manifests).unwrap();
    let mut base = build();
    mw_packs::builtin().append_items(&plan, &mut base).unwrap();
    let known = base.build().unwrap().0;
    let mut catalog = build();
    mw_packs::builtin()
        .append_items(&plan, &mut catalog)
        .unwrap();
    mw_packs::builtin()
        .append_late_items(&plan, &mut catalog, &known)
        .unwrap();
    let (items, recipes) = catalog.build().unwrap();

    type Shape = (usize, usize, Vec<Option<ItemId>>);
    let mirrored = |w: usize, cells: &[Option<ItemId>]| -> Vec<Option<ItemId>> {
        cells
            .chunks(w)
            .flat_map(|r| r.iter().rev().copied())
            .collect()
    };
    let mut first: BTreeMap<Shape, &Recipe> = BTreeMap::new();
    let mut hidden = Vec::new();
    for r in recipes.all() {
        let Kind::Shaped { w, h, cells } = &r.kind else {
            continue;
        };
        if r.station != "hand" && r.station != "workbench" {
            continue;
        }
        let flipped = (*w, *h, mirrored(*w, cells));
        match first
            .get(&(*w, *h, cells.clone()))
            .or_else(|| first.get(&flipped))
        {
            Some(a) if a.output.item != r.output.item => hidden.push(format!(
                "{} 合不出来：和 {} 摆法相同",
                items.get(r.output.item).key,
                items.get(a.output.item).key
            )),
            Some(_) => {}
            None => {
                first.insert((*w, *h, cells.clone()), r);
            }
        }
    }
    assert!(hidden.is_empty(), "{}", hidden.join("\n"));
}
