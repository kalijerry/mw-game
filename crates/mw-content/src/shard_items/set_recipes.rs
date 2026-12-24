//! 此前没有配方的成套件和灶台器具（工作台，数量暂定）：走道、护栏、梯架、楼梯、
//! 几种门、灶台与厨具。

use serde_json::{json, Map, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 产物、件数、摆法、摆法里各字母代表的料。
pub(super) type Row = (
    &'static str,
    u32,
    &'static [&'static str],
    &'static [(&'static str, &'static str)],
);

const KITCHEN: &[(&str, &str)] = &[
    ("P", "iron_plate"),
    ("C", "cobble"),
    ("G", "glass"),
    ("W", "wire"),
    ("R", "iron_rod"),
];
const WOOD: &[(&str, &str)] = &[("P", "plank"), ("S", "stick")];
const IRON: &[(&str, &str)] = &[("P", "iron_plate"), ("R", "iron_rod")];
const STEEL: &[(&str, &str)] = &[("P", "plate_steel"), ("R", "rod_steel")];
const TITANIUM: &[(&str, &str)] = &[("P", "plate_titanium"), ("R", "rod_titanium")];

/// 一种金属的走道面、护栏和楼梯摆法相同，只换料。
const DECK: &[&str] = &["PPP", "R R"];
const RAIL: &[&str] = &["RRR", "R R"];
const STAIR: &[&str] = &["P  ", "PP ", "RRR"];
const LADDER: &[&str] = &["R R", "RRR", "R R"];

const ROWS: &[Row] = &[
    ("catwalk_wood", 6, &["SSS", "PPP"], WOOD),
    (
        "catwalk_glass",
        6,
        &["GGG", "R R"],
        &[("G", "glass"), ("R", "iron_rod")],
    ),
    ("catwalk_iron", 8, DECK, IRON),
    ("catwalk_steel", 8, DECK, STEEL),
    ("catwalk_titanium", 8, DECK, TITANIUM),
    ("catwalk_rail_iron", 8, RAIL, IRON),
    ("catwalk_rail_steel", 8, RAIL, STEEL),
    ("catwalk_rail_titanium", 8, RAIL, TITANIUM),
    ("catwalk_stair_iron", 6, STAIR, IRON),
    ("catwalk_stair_steel", 6, STAIR, STEEL),
    ("catwalk_stair_titanium", 6, STAIR, TITANIUM),
    ("catwalk_ladder_iron", 8, LADDER, IRON),
    ("catwalk_ladder_titanium", 8, LADDER, TITANIUM),
    (
        "catwalk_cable",
        8,
        &["R", "W", "R"],
        &[("R", "iron_rod"), ("W", "wire")],
    ),
    ("door_wood", 1, &["PP", "PS", "PP"], WOOD),
    ("door_saloon", 1, &["P P", "PSP", "P P"], WOOD),
    ("door_bars", 2, &["RRR", "RRR"], IRON),
    (
        "door_sliding",
        2,
        &["PGP", "PGP"],
        &[("P", "iron_plate"), ("G", "glass")],
    ),
    (
        "door_airlock",
        1,
        &["PPP", "PGP", "PPP"],
        &[("P", "plate_steel"), ("G", "glass")],
    ),
    ("hatch_steel", 2, &["PRP", "PRP"], STEEL),
    ("fence_gate_steel", 2, &["RPR", "RPR"], STEEL),
    ("pressure_plate_steel", 1, &["PP"], STEEL),
    ("stove_hub", 1, &["PPP", "C C", "CCC"], KITCHEN),
    ("stove_electric_t1", 1, &["PGP", "PWP", "PPP"], KITCHEN),
    ("cookware_board", 1, &["PP", "SS"], WOOD),
    ("cookware_pan", 1, &["P P", " PR"], IRON),
    ("cookware_earth_oven", 1, &["CCC", "CPC", "CCC"], KITCHEN),
    ("cookware_juicer", 1, &["G G", "GRG", "PPP"], KITCHEN),
    ("cookware_ferment_jar", 1, &["G G", "G G", "PPP"], KITCHEN),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn set_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}

/// 把一张摆法表转成工作台配方。
pub(super) fn rows_to_recipes(rows: &[Row], exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let used = |shape: &[&str], letter: &str| shape.iter().any(|line| line.contains(letter));
    rows.iter()
        .filter_map(|&(item, count, shape, letters)| {
            let letters: Vec<_> = letters.iter().filter(|l| used(shape, l.0)).collect();
            if !exists(item) || !letters.iter().all(|l| exists(l.1)) {
                return None;
            }
            let key: Map<String, Value> = letters
                .iter()
                .map(|l| (l.0.to_owned(), json!(l.1)))
                .collect();
            Some(
                json!({"id": format!("{PROVISIONAL_PREFIX}{item}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": item, "count": count}}),
            )
        })
        .collect()
}
