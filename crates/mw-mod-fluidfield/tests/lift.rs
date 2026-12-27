//! 钻井和井口液：打到储层才出液，办法决定田给多少，地层压力掉下来后自喷停。

use mw_fluidfield::reservoir::{Bit, Mud, Reservoir};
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
/// 从 10 起依次是软、中硬、硬钻头配轻、重泥浆的钻进流体。
const BORES: [(Bit, Mud); 6] = [
    (Bit::Soft, Mud::Light),
    (Bit::Soft, Mud::Heavy),
    (Bit::Medium, Mud::Light),
    (Bit::Medium, Mud::Heavy),
    (Bit::Hard, Mud::Light),
    (Bit::Hard, Mud::Heavy),
];

fn wells() -> Wells {
    let mut names = BTreeMap::from(
        [
            (WELL, "well_fluid"),
            (LIFTED, "lifted_fluid"),
            (FRACTURED, "fractured_fluid"),
        ]
        .map(|(i, n)| (i, n.to_string())),
    );
    for (i, (bit, mud)) in BORES.iter().enumerate() {
        let name = format!("bore_{bit:?}_{mud:?}").to_lowercase();
        names.insert(10 + i as u32, name);
    }
    Wells::new(SEED, names)
}

fn reservoir(pos: BlockPos) -> Reservoir {
    let field = LatticeFields::new(SEED).field_at(pos.x, pos.z);
    Reservoir::of(&field.expect("井下有田"))
}

fn tool(bit: Bit, mud: Mud) -> u32 {
    10 + BORES.iter().position(|b| *b == (bit, mud)).unwrap() as u32
}

/// 按勘测建议打到底，返回用掉的周期数。
fn drill(gate: &mut Wells, pos: BlockPos) -> u32 {
    let res = reservoir(pos);
    let fluid = tool(res.bit(), res.advised_mud());
    let mut cycles = 0;
    while gate.draw(pos, fluid, 2_000) > 0 {
        cycles += 1;
        assert!(cycles < 100, "应能打到底");
    }
    assert_eq!(gate.drilled(pos), res.depth);
    cycles
}

fn drilled(pos: BlockPos) -> Wells {
    let mut gate = wells();
    drill(&mut gate, pos);
    gate
}

/// 找一口一打完就能自喷的原油井。
fn flowing_well() -> BlockPos {
    let map = LatticeFields::new(SEED);
    (-20_000..20_000)
        .step_by(48)
        .map(|x| BlockPos::new(x, 40, 0))
        .find(|p| {
            map.field_at(p.x, p.z)
                .is_some_and(|f| f.fluid == "crude_oil")
                && drilled(*p).draw(*p, WELL, u32::MAX) > 0
        })
        .expect("种子里应有能自喷的油田")
}

#[test]
fn an_undrilled_spot_gives_no_well_fluid() {
    let pos = flowing_well();
    assert_eq!(wells().draw(pos, WELL, u32::MAX), 0);
}

#[test]
fn the_wrong_bit_takes_longer_and_light_mud_kicks_on_high_pressure() {
    let pos = flowing_well();
    let res = reservoir(pos);
    let wrong = if res.bit() == Bit::Soft {
        Bit::Hard
    } else {
        Bit::Soft
    };
    let mut slow = wells();
    let mut cycles = 0;
    while slow.draw(pos, tool(wrong, res.advised_mud()), 2_000) > 0 {
        cycles += 1;
    }
    assert!(cycles > drill(&mut wells(), pos));
    if res.advised_mud() == Mud::Heavy {
        assert_eq!(wells().draw(pos, tool(res.bit(), Mud::Light), 2_000), 0);
    }
}

#[test]
fn drilling_progress_survives_save_and_load() {
    let pos = flowing_well();
    let res = reservoir(pos);
    let mut gate = wells();
    gate.draw(pos, tool(res.bit(), res.advised_mud()), 2_000);
    let mut back = wells();
    back.load(&gate.save()).unwrap();
    assert_eq!(back.drilled(pos), gate.drilled(pos));
    assert!(back.drilled(pos) > 0);
}

#[test]
fn fracturing_gives_more_at_once() {
    let pos = flowing_well();
    let natural = drilled(pos).draw(pos, WELL, u32::MAX);
    let fractured = drilled(pos).draw(pos, FRACTURED, u32::MAX);
    assert_eq!(fractured, natural * 2);
}

#[test]
fn natural_flow_dies_first_and_gas_lift_keeps_producing() {
    let pos = flowing_well();
    let mut gate = drilled(pos);
    let mut now = 0;
    while gate.draw(pos, WELL, u32::MAX) > 0 {
        now += CYCLE_MS;
        gate.at(now);
        assert!(now < CYCLE_MS * 10_000, "自喷应会停");
    }
    gate.at(now + CYCLE_MS);
    assert!(gate.draw(pos, LIFTED, u32::MAX) > 0);
}

#[test]
fn water_cut_and_fracture_decay_with_well_age() {
    let pos = flowing_well();
    let mut gate = drilled(pos);
    let first = gate.draw(pos, FRACTURED, u32::MAX);
    let mut now = 0;
    for _ in 0..60 {
        now += CYCLE_MS;
        gate.at(now);
        gate.draw(pos, FRACTURED, u32::MAX);
    }
    assert!(gate.draw(pos, FRACTURED, u32::MAX) == 0, "同一周期只给一次");
    now += CYCLE_MS;
    gate.at(now);
    assert!(gate.draw(pos, FRACTURED, u32::MAX) < first / 2);

    let mut back = wells();
    back.load(&gate.save()).unwrap();
    assert_eq!(back.save(), gate.save());
}

#[test]
fn crowded_wells_waste_part_of_the_reserve() {
    let pos = flowing_well();
    let next = BlockPos::new(pos.x, pos.y + 1, pos.z);
    let mut alone = drilled(pos);
    let mut crowded = drilled(pos);
    drill(&mut crowded, next);
    let left = |gate: &mut Wells| {
        gate.draw(pos, WELL, u32::MAX);
        gate.at(CYCLE_MS);
        gate.draw(pos, WELL, u32::MAX)
    };
    assert!(left(&mut crowded) <= left(&mut alone));
}
