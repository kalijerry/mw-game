//! 轨道舱段的舱壳：完整版四型舱段要先过试压，轻量版一步装配；漏件能补回来。

use mw_packs::Edition;
use std::collections::BTreeMap;

const MODULES: [&str; 4] = ["orb_hub", "orb_grid", "orb_air", "orb_lab"];

/// 产出 `made` 的装配配方里有没有用到 `part`。
fn uses(edition: Edition, made: &str, part: &str) -> bool {
    let (items, recipes) = mw_play::edition_items(edition).expect("物品表");
    let made = recipes.makers(items.id(made).expect(made));
    let part = items.id(part).expect(part);
    let recipe = made.first().expect("有配方");
    recipe.ingredients().iter().any(|i| i.item == part)
}

#[test]
fn only_the_full_edition_needs_a_tested_shell() {
    for module in MODULES {
        assert!(uses(Edition::Full, module, "tight_shell"), "{module}");
        assert!(!uses(Edition::Light, module, "tight_shell"), "{module}");
    }
}

/// 照工序表把一批走到底：试压出的漏件找漏、补焊、再试压，一节舱壳也不丢。
#[test]
fn a_leaking_shell_returns_to_the_line() {
    let book = mw_play::station_book().expect("工序资料");
    let mut stock: BTreeMap<&str, u32> =
        BTreeMap::from([("station_panel", 4), ("orb_ring", 2), ("rod_titanium", 1)]);
    let mut run = |out: &str, from: &str| {
        let recipe = book
            .fluids()
            .iter()
            .find(|r| {
                r.items_out.iter().any(|o| o.0 == out) && r.items_in.iter().any(|i| i.0 == from)
            })
            .unwrap_or_else(|| panic!("缺从 {from} 做 {out} 的工序"));
        for (item, n) in &recipe.items_in {
            let have = stock.entry(item.as_str()).or_default();
            *have = have.checked_sub(*n).expect("料够");
        }
        for (item, n) in &recipe.items_out {
            *stock.entry(item.as_str()).or_default() += n;
        }
    };
    run("welded_shell", "station_panel");
    run("tight_shell", "welded_shell");
    run("marked_shell", "leaky_shell");
    run("welded_shell", "marked_shell");
    assert_eq!(stock["tight_shell"], 3);
    assert_eq!(stock["welded_shell"], 1);
    assert_eq!(stock["leaky_shell"] + stock["marked_shell"], 0);
}
