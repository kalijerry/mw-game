//! 站段发射总装：完整版几条线汇到一起、轻量版一步装配；电子舱故障件能返修；整批订窗口更省。

use mw_packs::Edition;
use std::collections::BTreeMap;

const MODULES: [&str; 4] = ["orb_hub", "orb_grid", "orb_air", "orb_lab"];
const LINES: [&str; 4] = [
    "payload_fairing",
    "avionics_bay",
    "upper_turbopump",
    "launch_slot",
];

/// 产出 `made` 的装配配方里有没有用到 `part`。
fn uses(edition: Edition, made: &str, part: &str) -> bool {
    let (items, recipes) = mw_play::edition_items(edition).expect("物品表");
    let made = recipes.makers(items.id(made).expect(made));
    let part = items.id(part).expect(part);
    let recipe = made.first().expect("有配方");
    recipe.ingredients().iter().any(|i| i.item == part)
}

#[test]
fn only_the_full_edition_gathers_every_line_at_the_stack() {
    for module in MODULES {
        let ship = format!("{module}_ship");
        for part in LINES {
            assert!(uses(Edition::Full, &ship, part), "{ship} {part}");
            assert!(!uses(Edition::Light, &ship, part), "{ship} {part}");
        }
    }
    assert!(uses(Edition::Full, "orb_ice_ship", "launch_slot"));
    assert!(!uses(Edition::Light, "orb_ice_ship", "launch_slot"));
}

#[test]
fn a_faulty_avionics_bay_is_reworked_and_tested_again() {
    let book = mw_play::station_book().expect("工序资料");
    let mut stock: BTreeMap<&str, u32> = BTreeMap::from([("avionics_raw", 4), ("ic_g2_prime", 1)]);
    for (out, from) in [
        ("avionics_bay", "avionics_raw"),
        ("avionics_raw", "avionics_fault"),
    ] {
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
    }
    assert_eq!((stock["avionics_bay"], stock["avionics_raw"]), (3, 1));
    assert_eq!(stock["avionics_fault"], 0);
}

/// 整批订窗口每个号省一半料，代价是第一个号出来得晚。
#[test]
fn a_batch_booking_saves_material_and_takes_longer() {
    let book = mw_play::station_book().expect("工序资料");
    let slots = |n: u32| {
        let recipe = book
            .fluids()
            .iter()
            .find(|r| r.items_out.iter().any(|o| o.0 == "launch_slot" && o.1 == n))
            .expect("排批工序");
        (recipe.items_in[0].1, recipe.time_ms)
    };
    let ((single, quick), (batch, slow)) = (slots(1), slots(4));
    assert!(batch < single * 4);
    assert!(slow > quick);
}
