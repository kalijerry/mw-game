//! 不经装配机的工作台配方。
use super::*;

/// 水车、风车和石器时代的工位在工作台上用早期材料做，不经装配机。
pub(super) fn wheel(key: &str) -> Option<Value> {
    let (shape, parts) = match key {
        "waterwheel_t0" => (
            ["PSP", "SLS", "PSP"],
            json!({"P": "plank", "S": "stick", "L": "linkage"}),
        ),
        "waterwheel_t1" => (
            ["BGB", "GWG", "BGB"],
            json!({"B": "plate_bronze", "G": "gear", "W": "waterwheel_t0"}),
        ),
        "wind_hub" => (
            ["PSP", "SGS", "PLP"],
            json!({"P": "plank", "S": "stick", "G": "gear", "L": "linkage"}),
        ),
        k if k.starts_with("wind_turbine_") => (
            [" B ", " H ", "B B"],
            json!({"B": k.replace("wind_turbine", "blade"), "H": "wind_hub"}),
        ),
        "animal_capstan" => (
            ["SSS", " L ", "PLP"],
            json!({"S": "stick", "L": "linkage", "P": "plank"}),
        ),
        "overshot_wheel" => (
            ["PSP", "PLP", "PSP"],
            json!({"P": "plank", "S": "stick", "L": "linkage"}),
        ),
        "trip_hammer" => (
            ["SLS", " A ", "C C"],
            json!({"S": "stick", "L": "linkage", "A": "anvil", "C": "cobble"}),
        ),
        "cable_winder" => (
            ["GNG", "SPS", "III"],
            json!({"G": "gear", "N": "era_plan_electric", "S": "drive_shaft",
                   "P": "plate_brass", "I": "iron_plate"}),
        ),
        "anvil" => (["III", " I ", "III"], json!({"I": "iron_ingot"})),
        "earth_kiln" => (["CCC", "C C", "KKK"], json!({"C": "clay", "K": "cobble"})),
        "tanning_vat" => (["P P", "P P", "CPC"], json!({"P": "plank", "C": "cobble"})),
        "bone_bench" => (["CCC", "L L", "L L"], json!({"C": "cobble", "L": "log"})),
        "lime_kiln" => (
            ["CCC", "C C", "CFC"],
            json!({"C": "cobble", "F": "furnace"}),
        ),
        "crucible_furnace" => (["K K", "KFK", "KKK"], json!({"K": "clay", "F": "furnace"})),
        "water_mill" => (
            ["PLP", "PMP", "CCC"],
            json!({"P": "plank", "L": "linkage", "M": "grain_mill", "C": "cobble"}),
        ),
        "lime_pit" => (["C C", "C C", "CCC"], json!({"C": "cobble"})),
        "sieve" => (["S S", "FFF", "S S"], json!({"S": "stick", "F": "fiber"})),
        "grain_mill" => (
            ["SSS", "CCC", "PLP"],
            json!({"S": "stick", "C": "cobble", "P": "plank", "L": "log"}),
        ),
        _ => match super::super::iron_age_recipes::station(key) {
            Some(parts) => parts,
            None => return super::super::era_recipes::wall(key),
        },
    };
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "workbench",
        "shape": shape, "key": parts, "output": {"item": key, "count": 1}}),
    )
}
