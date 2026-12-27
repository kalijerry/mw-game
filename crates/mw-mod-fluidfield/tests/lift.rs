//! 井口液：办法决定田给多少，地层压力掉下来后自喷停，气举还能出。

use mw_fluidfield::{FieldMap, CYCLE_MS};
use mw_machine::SourceGate;
use mw_mod_fluidfield::Wells;
use mw_world::BlockPos;
use mw_worldgen::LatticeFields;
use std::collections::BTreeMap;

const SEED: i64 = 9;
const WELL: u32 = 1;
const LIFTED: u32 = 2;
const FRACTURED: u32 = 3;

fn wells() -> Wells {
    let names = [
        (WELL, "well_fluid"),
        (LIFTED, "lifted_fluid"),
        (FRACTURED, "fractured_fluid"),
    ];
    Wells::new(SEED, BTreeMap::from(names.map(|(i, n)| (i, n.to_string()))))
}

/// 找一口一开始就能自喷的原油井。
fn flowing_well() -> BlockPos {
    let map = LatticeFields::new(SEED);
    (-20_000..20_000)
        .step_by(48)
        .map(|x| BlockPos::new(x, 40, 0))
        .find(|p| {
            map.field_at(p.x, p.z)
                .is_some_and(|f| f.fluid == "crude_oil")
                && wells().draw(*p, WELL, u32::MAX) > 0
        })
        .expect("种子里应有能自喷的油田")
}

#[test]
fn fracturing_gives_more_at_once() {
    let pos = flowing_well();
    let natural = wells().draw(pos, WELL, u32::MAX);
    let fractured = wells().draw(pos, FRACTURED, u32::MAX);
    assert_eq!(fractured, natural * 2);
}

#[test]
fn natural_flow_dies_first_and_gas_lift_keeps_producing() {
    let pos = flowing_well();
    let mut gate = wells();
    let mut now = 0;
    while gate.draw(pos, WELL, u32::MAX) > 0 {
        now += CYCLE_MS;
        gate.at(now);
        assert!(now < CYCLE_MS * 10_000, "自喷应会停");
    }
    gate.at(now + CYCLE_MS);
    assert!(gate.draw(pos, LIFTED, u32::MAX) > 0);
}
