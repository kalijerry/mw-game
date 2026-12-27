//! 轨道舱段的舱壳：完整版四型舱段要先过试压、热试验和内装，轻量版一步装配；漏件能补回来。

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
        assert!(uses(Edition::Full, module, "proven_bay"), "{module}");
        assert!(!uses(Edition::Light, module, "proven_bay"), "{module}");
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

/// 通用内装舱比任何一型专用内装都费料，换来四型都能用。
#[test]
fn the_general_bay_trades_material_for_flexibility() {
    for part in ["pipe_run", "equipment_rack", "trim_panel"] {
        assert!(needs("general_kit", part) > needs("lean_kit", part));
    }
    for module in MODULES {
        // 专用路线：专用内装舱在联试台上直接装成这一型。
        assert_eq!(needs(module, "lean_bay"), 1);
    }
}

/// 内装要三种机器人接力：配料、拧紧、布线，缺一道到不了成舱；工时一比三比二。
#[test]
fn outfitting_passes_through_three_robot_docks() {
    let book = mw_play::station_book().expect("工序资料");
    let step = |out: &str| {
        let recipe = book
            .fluids()
            .iter()
            .find(|r| r.items_out.iter().any(|o| o.0 == out))
            .unwrap_or_else(|| panic!("没有产出 {out} 的工序"));
        (recipe.station.as_str(), recipe.time_ms)
    };
    for (kit, bolted, bay) in [
        ("general_kit", "bolted_general", "general_bay"),
        ("lean_kit", "bolted_lean", "lean_bay"),
    ] {
        let (haul, fasten, wire) = (step(kit), step(bolted), step(bay));
        assert_eq!(
            [haul.0, fasten.0, wire.0],
            ["stw_haul_dock", "stw_fit_bay", "stw_wire_dock"]
        );
        assert_eq!((fasten.1, wire.1), (haul.1 * 3, haul.1 * 2));
        assert_eq!(needs(bolted, kit), 1);
        assert_eq!(needs(bay, bolted), 1);
    }
}

/// 产出 `out` 的那道工序要几个 `part`。
fn needs(out: &str, part: &str) -> u32 {
    let book = mw_play::station_book().expect("工序资料");
    let recipe = book
        .fluids()
        .iter()
        .find(|r| r.items_out.iter().any(|o| o.0 == out))
        .unwrap_or_else(|| panic!("没有产出 {out} 的工序"));
    let found = recipe.items_in.iter().find(|i| i.0 == part);
    found.unwrap_or_else(|| panic!("{out} 不用 {part}")).1
}
