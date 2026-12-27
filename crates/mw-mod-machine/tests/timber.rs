//! 木材深加工从原木走到胶合板和防腐木，数量照 `data/timber_chem.json` 手算（暂定值）。

mod kit;
mod steam_rig;
use kit::{fill, out_tank};
use steam_rig::{made, place, put, run, tank, SPOT};

#[test]
fn a_retort_fed_wood_gas_trades_charcoal_for_more_gas() {
    let mut cold = place("base:wood_retort");
    put(&mut cold, "log", 4);
    run(&mut cold);
    assert_eq!(made(&cold, "charcoal"), 5);
    assert_eq!(out_tank(&cold, SPOT, 0), tank("wood_tar", 250));
    assert_eq!(out_tank(&cold, SPOT, 2), tank("wood_gas", 300));

    let mut hot = place("base:wood_retort");
    put(&mut hot, "log", 4);
    fill(&mut hot, SPOT, 0, "wood_gas", 200);
    run(&mut hot);
    assert_eq!(made(&hot, "charcoal"), 4);
    assert_eq!(out_tank(&hot, SPOT, 0), tank("wood_tar", 100));
    assert_eq!(out_tank(&hot, SPOT, 2), tank("wood_gas", 800));
}

#[test]
fn planks_dry_on_the_retorts_gas_and_soak_up_its_tar() {
    let mut kiln = place("base:lumber_kiln");
    put(&mut kiln, "plank", 8);
    fill(&mut kiln, SPOT, 0, "wood_gas", 300);
    run(&mut kiln);
    assert_eq!(made(&kiln, "dry_lumber"), 8);

    let mut tank_house = place("base:pressure_impregnator");
    put(&mut tank_house, "dry_lumber", 4);
    fill(&mut tank_house, SPOT, 0, "wood_tar", 500);
    run(&mut tank_house);
    assert_eq!(made(&tank_house, "treated_timber"), 4);
}

#[test]
fn a_log_peeled_and_glued_goes_further_than_sawn_planks() {
    let mut lathe = place("base:veneer_lathe");
    put(&mut lathe, "log", 2);
    run(&mut lathe);
    assert_eq!(made(&lathe, "veneer"), 12);

    let mut press = place("base:hot_press");
    put(&mut press, "veneer", 8);
    put(&mut press, "glue", 1);
    run(&mut press);
    assert_eq!(made(&press, "plywood"), 4);
}
