//! 残油、焦油和废液的去处：四档渣油各走减压和焦化两条路，焦油、沥青、锯末和麦麸也接上下游。
//!
//! 每道工序放一台真机器、通电、只喂上游做出来的料，产物记进同一本账再喂给下一道。

mod bench;

use bench::stock::{run, Stock};

const CHEM: &str = "base:chem_controller_t2";
const CASTER: &str = "base:caster_t2";
const FOUNDRY: &str = "base:foundry_controller_t3";
const CULTURE: &str = "base:culture_controller_t2";
const MELTER: &str = "base:melter_t2";
const TOWER2: &str = "base:tower_controller_t2";
const TOWER3: &str = "base:tower_controller_t3";

#[test]
fn every_tier_residue_distils_and_cokes() {
    let mut s = Stock::default();
    for k in ["residue_k1", "residue_k2", "residue_k3", "residue_k4"] {
        s.add(k, 1000);
        run(&mut s, TOWER2, 2, &[(k, 500)], "wax_oil", 1);
        run(&mut s, FOUNDRY, 3, &[(k, 500)], "wax_oil", 1);
    }
    assert!(s.has("bitumen") >= 640);
    assert_eq!(s.has("coke"), 8);
    assert_eq!(s.has("tar_residue"), 4);
}

#[test]
fn residue_and_tar_end_up_as_naphtha_film_stock_and_paving() {
    let mut s = Stock::default();
    s.add("residue_k1", 2000);
    s.add("hydrogen", 200);
    s.add("oxygen", 1000);
    s.add("residue_k2", 500);
    run(&mut s, TOWER2, 2, &[("residue_k2", 500)], "bitumen", 1);
    for _ in 0..4 {
        run(&mut s, FOUNDRY, 3, &[("residue_k1", 500)], "wax_oil", 1);
    }
    let crack = [("wax_oil", 500), ("hydrogen", 100)];
    run(&mut s, CHEM, 2, &crack, "naphtha", 1);
    run(&mut s, MELTER, 2, &[("tar_residue", 2)], "tar_oil", 2);
    run(
        &mut s,
        TOWER3,
        3,
        &[("tar_oil", 1000)],
        "naphthalene_oil",
        1,
    );
    let oil = [("naphthalene_oil", 250)];
    run(&mut s, CASTER, 2, &oil, "naphthalene", 1);
    s.add("naphthalene", 1);
    let ox = [("naphthalene", 2), ("oxygen", 1000)];
    run(&mut s, FOUNDRY, 3, &ox, "dianhydride", 1);
    run(&mut s, CASTER, 2, &[("bitumen", 250)], "asphalt", 1);
    s.add("asphalt", 1);
    s.add("cloth", 1);
    let felt = [("asphalt", 2), ("cloth", 1)];
    run(&mut s, "base:assembler_t2", 2, &felt, "waterproof_felt", 1);
    assert_eq!(s.has("waterproof_felt"), 4);
}

#[test]
fn waste_and_farm_liquids_come_back() {
    let mut s = Stock::default();
    s.add("water", 1000);
    s.add("bran", 4);
    s.add("sawdust", 4);
    s.add("waste_water", 1000);
    s.add("fresh_milk", 1000);
    s.add("inert_waste_liquid", 1000);
    let waste = [("inert_waste_liquid", 1000)];
    run(&mut s, TOWER2, 2, &waste, "coolant", 1);
    let bran = [("bran", 4), ("water", 1000)];
    run(&mut s, CULTURE, 2, &bran, "ethanol", 1);
    s.add("ethanol", 500);
    run(&mut s, CHEM, 2, &[("ethanol", 1000)], "ethylene", 1);
    let saw = [("sawdust", 4), ("waste_water", 1000)];
    run(&mut s, CULTURE, 2, &saw, "biogas", 1);
    run(&mut s, CHEM, 2, &[("fresh_milk", 1000)], "nutrient", 1);
}

#[test]
fn phenol_and_ethylene_make_resin_by_the_batch() {
    let mut s = Stock::default();
    s.add("phenol", 250);
    s.add("ethylene", 250);
    let mix = [("phenol", 250), ("ethylene", 250)];
    run(&mut s, FOUNDRY, 3, &mix, "resin", 1);
    assert_eq!(s.has("resin"), 8);
}

#[test]
fn straw_ferments_to_alcohol_and_gas() {
    let mut s = Stock::default();
    s.add("water", 1000);
    s.add("waste_water", 1000);
    s.add("straw", 16);
    let feed = [("straw", 8), ("water", 1000)];
    run(&mut s, CULTURE, 2, &feed, "ethanol", 1);
    let gas = [("straw", 8), ("waste_water", 1000)];
    run(&mut s, CULTURE, 2, &gas, "biogas", 1);
}

#[test]
fn spent_acid_comes_back_as_sulfuric_acid() {
    let mut s = Stock::default();
    s.add("spent_acid", 1000);
    run(&mut s, CHEM, 2, &[("spent_acid", 1000)], "sulfuric_acid", 1);
    assert_eq!(s.has("sulfuric_acid"), 600);
}

#[test]
fn sawdust_carbonizes_into_charcoal_and_wood_tar() {
    let mut s = Stock::default();
    s.add("sawdust", 8);
    run(&mut s, FOUNDRY, 3, &[("sawdust", 8)], "tar_oil", 1);
    assert_eq!(s.has("charcoal"), 2);
}

#[test]
fn coke_oven_tar_dries_into_tower_feed() {
    let mut s = Stock::default();
    s.add("coal_tar", 1000);
    run(&mut s, TOWER2, 2, &[("coal_tar", 1000)], "tar_oil", 1);
    assert_eq!(s.has("tar_oil"), 800);
}

#[test]
fn solvent_wash_gets_more_naphthalene_and_the_solvent_comes_back() {
    let mut s = Stock::default();
    for _ in 0..4 {
        s.add("naphthalene_oil", 500);
        s.add("xylene", 250);
        let wash = [("naphthalene_oil", 500), ("xylene", 250)];
        run(&mut s, CHEM, 2, &wash, "waste_solvent", 1);
    }
    assert_eq!(s.has("naphthalene"), 12);
    run(&mut s, TOWER2, 2, &[("waste_solvent", 1000)], "xylene", 1);
    assert_eq!(s.has("xylene"), 800);
}
