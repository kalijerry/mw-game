//! 汽轮机叶轮、风机叶片和木柴的工作台配方（数量暂定）。
//!
//! 叶轮按能级走铁、钢、钛、钨、高温合金，每升一级拿上一级做轮芯。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

/// 四片本时代的板围住轮芯。
const WHEEL: &[&str] = &[" P ", "PCP", " P "];

macro_rules! wheel {
    ($core:literal, $plate:literal) => {
        &[("C", $core), ("P", $plate)]
    };
}

const ROWS: &[Row] = &[
    (
        "turbine_rotor_iron",
        1,
        WHEEL,
        wheel!("iron_rod", "iron_plate"),
    ),
    (
        "turbine_rotor_steel",
        1,
        WHEEL,
        wheel!("turbine_rotor_iron", "plate_steel"),
    ),
    (
        "turbine_rotor_titanium",
        1,
        WHEEL,
        wheel!("turbine_rotor_steel", "plate_titanium"),
    ),
    (
        "turbine_rotor_refractory",
        1,
        WHEEL,
        wheel!("turbine_rotor_titanium", "plate_tungsten"),
    ),
    (
        "turbine_rotor_superalloy",
        1,
        WHEEL,
        wheel!("turbine_rotor_refractory", "turbine_blade"),
    ),
    // 风机叶片：木的用木板和木棍，金属的用铁板，复合的用木板夹铝板。
    (
        "blade_wood",
        1,
        &[" PP", " SP", "S  "],
        &[("P", "plank"), ("S", "stick")],
    ),
    (
        "blade_metal",
        1,
        &[" PP", " IP", "I  "],
        &[("P", "iron_plate"), ("I", "iron_ingot")],
    ),
    (
        "blade_composite",
        1,
        &[" CC", " SC", "S  "],
        &[("C", "plank"), ("S", "plate_aluminum")],
    ),
    ("firewood", 4, &["LL"], &[("L", "log")]),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn rotor_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
