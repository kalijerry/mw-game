//! 蒸汽时代从黏土和煤走到钢锭：每台设备由蒸汽机经传动轴带动，只给上一道工序做得出的料。
//! 数量照 `data/coke_chem.json` 的配方手算（暂定值）。

mod kit;
mod steam_rig;
use kit::{fill, out_tank};
use steam_rig::{choose, made, place, put, run, tank, SPOT};
#[test]
fn a_coke_oven_splits_washed_coal_three_ways() {
    let mut shop = place("base:coke_oven");
    choose(&mut shop, Some("washed_coal"), "hot_coke");
    put(&mut shop, "washed_coal", 4);
    run(&mut shop);
    assert_eq!(made(&shop, "hot_coke"), 4);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("coal_tar", 100));
    assert_eq!(out_tank(&shop, SPOT, 1), tank("coal_gas", 600));
}

#[test]
fn coal_gas_raises_steam_without_any_power() {
    let mut shop = place("base:gas_boiler");
    fill(&mut shop, SPOT, 0, "coal_gas", 200);
    fill(&mut shop, SPOT, 1, "water", 1_000);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("steam", 1_000));
}

#[test]
fn the_kiln_fires_each_brick_from_what_the_step_before_made() {
    let mut shop = place("base:tunnel_kiln");
    choose(&mut shop, Some("green_silica_brick"), "silica_brick");
    put(&mut shop, "green_silica_brick", 4);
    fill(&mut shop, SPOT, 0, "coal_gas", 800);
    run(&mut shop);
    assert_eq!(made(&shop, "silica_brick"), 4);

    let mut shop = place("base:tunnel_kiln");
    choose(&mut shop, Some("magnesia"), "magnesia_brick");
    put(&mut shop, "magnesia", 4);
    fill(&mut shop, SPOT, 0, "coal_tar", 400);
    run(&mut shop);
    assert_eq!(made(&shop, "magnesia_brick"), 4);
}

#[test]
fn ore_goes_through_blast_ladle_converter_and_mould_into_steel() {
    let mut shop = place("base:hot_stove");
    fill(&mut shop, SPOT, 0, "coal_gas", 400);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("hot_blast", 1_200));

    let mut shop = place("base:iron_blast_furnace");
    choose(&mut shop, Some("iron_ore"), "molten_iron");
    for (k, n) in [("iron_ore", 6), ("coke", 4), ("limestone", 1)] {
        put(&mut shop, k, n);
    }
    // 不送热风也能炼，多费一倍焦。
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_iron", 500));
    assert_eq!(made(&shop, "slag"), 2);

    let mut shop = place("base:desulfur_ladle");
    put(&mut shop, "limestone", 1);
    fill(&mut shop, SPOT, 0, "molten_iron", 500);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("desulfurized_iron", 500));

    let mut shop = place("base:acid_converter");
    fill(&mut shop, SPOT, 0, "desulfurized_iron", 500);
    fill(&mut shop, SPOT, 1, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_steel", 500));

    let mut shop = place("base:ingot_mould");
    choose(&mut shop, None, "ingot_steel");
    fill(&mut shop, SPOT, 0, "molten_steel", 500);
    run(&mut shop);
    assert_eq!(made(&shop, "ingot_steel"), 5);
}

#[test]
fn a_magnesia_lining_takes_raw_iron_and_a_silica_lining_does_not() {
    let mut shop = place("base:steel_converter");
    put(&mut shop, "limestone", 2);
    fill(&mut shop, SPOT, 0, "molten_iron", 500);
    fill(&mut shop, SPOT, 1, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_steel", 500));
    assert_eq!(made(&shop, "slag"), 2);

    let mut shop = place("base:acid_converter");
    fill(&mut shop, SPOT, 0, "molten_iron", 500);
    fill(&mut shop, SPOT, 1, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), None);
}
