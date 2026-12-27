//! 换叶轮时旧件退不退得回来。

use super::*;
use mw_machine::{Inventory, Machine};
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

const KEYS: [&str; 9] = [
    "turbine_rotor_iron",
    "turbine_rotor_steel",
    "turbine_rotor_titanium",
    "turbine_rotor_refractory",
    "turbine_rotor_superalloy",
    BLISK_KEY,
    WORN_KEYS[0],
    WORN_KEYS[1],
    "coal",
];

fn id(key: &str) -> u32 {
    KEYS.iter().position(|k| *k == key).unwrap() as u32
}

fn controller() -> (Arc<RwLock<Machine>>, Ports, Ids) {
    let port = mw_power::Port {
        node: 0,
        tier: 3,
        width: 1,
        seq: 0,
    };
    let machine = Machine::new(3, 0, port, Inventory::new(0), Inventory::new(0));
    let cell = Arc::new(RwLock::new(machine));
    let at = BlockPos::new(0, 0, 0);
    let ports = Ports::with(Role::Controller, at, Arc::downgrade(&cell));
    let ids = Ids::resolve(
        |k| KEYS.iter().position(|x| *x == k).map(|i| i as u32),
        |_| None,
    );
    open_controller(at, &ports, &ids);
    (cell, ports, ids)
}

/// 一台装着磨光叶轮的汽轮机。
fn worn(idx: u8) -> SteamTurbine {
    let mut t = turbine_with(preset(idx)).unwrap();
    let flow = t.rotor().best_ml_s;
    let io = TurbineIo {
        valve_ml_s: flow,
        steam_in_tank_ml: 0,
        upstream_ml_s: flow,
        load_units_s: u64::MAX / 4_000_000,
        port_cap: u64::MAX / 4_000_000,
        water_room_ml: u64::MAX / 20_000,
    };
    t.advance(t.rotor().life_s * 1000, &io);
    assert!(t.worn());
    SteamTurbine {
        fitted: Some((idx, t)),
        valve: None,
    }
}

fn swap(turbine: &mut SteamTurbine, ports: &Ports, ids: &Ids) {
    turbine.fit(&Run {
        dt_ms: 50,
        room_mu: 0,
        cap: 0,
        grid_units: 0,
        ports,
        ids,
    });
}

fn give(cell: &Arc<RwLock<Machine>>, key: &str) {
    assert_eq!(cell.write().unwrap().input.insert(id(key), 1), 1);
}

fn returned(cell: &Arc<RwLock<Machine>>) -> [u32; 2] {
    let m = cell.read().unwrap();
    WORN_KEYS.map(|k| m.output.count(id(k)))
}

#[test]
fn a_worn_top_rotor_comes_back_as_the_kind_it_was() {
    let (cell, ports, ids) = controller();
    let mut turbine = worn(4);
    swap(&mut turbine, &ports, &ids);
    assert_eq!(returned(&cell), [0, 0], "没有备件就先接着转");
    assert_eq!(turbine.rotor().map(|r| r.0), Some(4));
    give(&cell, BLISK_KEY);
    swap(&mut turbine, &ports, &ids);
    assert_eq!(returned(&cell), [1, 0]);
    assert_eq!(turbine.rotor(), Some((BLISK, 0)));
    let mut turbine = worn(BLISK);
    let back = SteamTurbine::restore(&turbine.save()).unwrap();
    assert_eq!(back.rotor().map(|r| r.0), Some(BLISK));
    give(&cell, "turbine_rotor_superalloy");
    swap(&mut turbine, &ports, &ids);
    assert_eq!(returned(&cell), [1, 1]);
}

#[test]
fn a_full_output_keeps_the_worn_rotor_in_place() {
    let (cell, ports, ids) = controller();
    cell.write()
        .unwrap()
        .output
        .insert(id(WORN_KEYS[0]), WORN_CAP);
    give(&cell, BLISK_KEY);
    let mut turbine = worn(4);
    swap(&mut turbine, &ports, &ids);
    assert_eq!(turbine.rotor().map(|r| r.0), Some(4));
    assert_eq!(cell.read().unwrap().input.count(id(BLISK_KEY)), 1);
}
