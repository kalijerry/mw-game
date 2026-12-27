//! 软水、高压汽、减温减压和烘干：冷凝水回到锅炉。数量照 `data/steam_water.json` 手算（暂定值）。

mod kit;
mod steam_rig;
use kit::{fill, out_tank};
use steam_rig::{choose, made, place, place_fuelled, put, run, run_fuelled, tank, SPOT};

#[test]
fn softened_water_raises_high_pressure_steam_that_steps_down_into_more() {
    let mut shop = place("base:water_softener");
    put(&mut shop, "salt", 1);
    fill(&mut shop, SPOT, 0, "water", 2_000);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("soft_water", 1_800));
    assert_eq!(out_tank(&shop, SPOT, 1), tank("waste_water", 200));

    let mut shop = place("base:hp_boiler");
    choose(&mut shop, Some("coke"), "hp_steam");
    put(&mut shop, "coke", 1);
    fill(&mut shop, SPOT, 0, "soft_water", 1_000);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("hp_steam", 1_000));

    let mut shop = place("base:reducing_station");
    fill(&mut shop, SPOT, 0, "hp_steam", 1_000);
    fill(&mut shop, SPOT, 1, "soft_water", 250);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("steam", 1_250));
}

#[test]
fn dried_bricks_fire_on_half_the_gas_and_the_condensate_comes_back() {
    let mut shop = place("base:steam_dryer");
    choose(
        &mut shop,
        Some("green_fireclay_brick"),
        "dried_fireclay_brick",
    );
    put(&mut shop, "green_fireclay_brick", 4);
    fill(&mut shop, SPOT, 0, "steam", 500);
    run(&mut shop);
    assert_eq!(made(&shop, "dried_fireclay_brick"), 4);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("soft_water", 300));

    let mut shop = place("base:tunnel_kiln");
    choose(&mut shop, Some("dried_fireclay_brick"), "firebrick");
    put(&mut shop, "dried_fireclay_brick", 4);
    fill(&mut shop, SPOT, 0, "coal_gas", 200);
    run(&mut shop);
    assert_eq!(made(&shop, "firebrick"), 4);
}

#[test]
fn a_steam_engine_also_runs_on_high_pressure_steam() {
    let mut shop = place_fuelled("base:steam_dryer", "hp_steam");
    put(&mut shop, "green_fireclay_brick", 4);
    fill(&mut shop, SPOT, 0, "steam", 500);
    run_fuelled(&mut shop, "hp_steam");
    assert_eq!(made(&shop, "dried_fireclay_brick"), 4);
}
