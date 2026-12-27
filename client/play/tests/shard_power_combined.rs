//! 联合循环：燃气发电机排出废气，液体火箱拿废气加水烧成蒸汽；废气没人接时照常发电。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::Registry;
use power_support::{at, blocks, row};

fn fluid(ind: &Industry, key: &str) -> u32 {
    (1..200)
        .find(|&i| ind.fluid_key(i) == Some(key))
        .unwrap_or_else(|| panic!("缺流体 {key}"))
}

/// 燃气发电机带一台压碎机，罐里装 `ml` 毫升轻质气。
fn generator(reg: &Registry, ml: u32) -> Industry {
    let mut ind = Industry::new(reg).unwrap();
    let (world, events) = row(
        reg,
        &[
            (0, "base:gas_generator_t1"),
            (1, "base:cable_t1"),
            (2, "base:crusher"),
        ],
    );
    ind.apply(&world, &events);
    let gas = fluid(&ind, "light_gas");
    ind.with_machine(at(0), |m| m.tanks_in[0].write().unwrap().fill(gas, ml))
        .unwrap()
        .unwrap();
    let ore = ind.items().id("copper_ore").unwrap().0;
    ind.with_machine(at(2), |m| m.input.insert(ore, 16))
        .unwrap();
    ind
}

fn tank_in(ind: &Industry) -> u32 {
    ind.read_machine(at(0), |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap()
}

fn exhaust(ind: &Industry) -> Option<(u32, u32)> {
    ind.read_machine(at(0), |m| m.tanks_out[0].read().unwrap().contents())
        .unwrap()
}

#[test]
fn gas_generator_leaves_three_parts_exhaust() {
    let reg = blocks();
    let mut ind = generator(&reg, 1000);
    for _ in 0..100 {
        ind.tick(0.1);
    }
    let burnt = 1000 - tank_in(&ind);
    assert!(burnt > 0);
    assert_eq!(exhaust(&ind), Some((fluid(&ind, "exhaust_gas"), burnt * 3)));
}

#[test]
fn a_full_exhaust_tank_does_not_stop_the_generator() {
    let reg = blocks();
    let mut ind = generator(&reg, 4000);
    let id = fluid(&ind, "exhaust_gas");
    ind.with_machine(at(0), |m| {
        m.tanks_out[0].write().unwrap().fill(id, u32::MAX)
    })
    .unwrap()
    .ok();
    let full = exhaust(&ind).unwrap().1;
    for _ in 0..100 {
        ind.tick(0.1);
    }
    assert!(tank_in(&ind) < 4000, "废气排掉，气照烧");
    assert_eq!(exhaust(&ind).unwrap().1, full);
}

#[test]
fn liquid_firebox_raises_steam_from_exhaust() {
    let reg = blocks();
    let mut ind = Industry::new(&reg).unwrap();
    let (world, events) = row(&reg, &[(0, "base:boiler_firebox_liquid_t2")]);
    ind.apply(&world, &events);
    let (water, gas) = (fluid(&ind, "water"), fluid(&ind, "exhaust_gas"));
    for (tank, id) in [(0, water), (1, gas)] {
        ind.with_machine(at(0), |m| m.tanks_in[tank].write().unwrap().fill(id, 600))
            .unwrap()
            .unwrap();
    }
    for _ in 0..150 {
        ind.tick(0.1);
    }
    let steam = fluid(&ind, "steam");
    assert_eq!(exhaust(&ind), Some((steam, 600)));
    assert_eq!(tank_in(&ind), 0);
}
