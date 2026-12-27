//! 六厅特产分拣、炼材与门网备件。保留存档里的物品键。
use serde_json::{json, Value};

pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut add = |out: &str, parts: &[&str]| {
        if exists(out) && parts.iter().all(|p| exists(p)) {
            rows.push(json!({
                "id": format!("shardm_realm_make_{out}"),
                "station": "workbench",
                "shapeless": parts,
                "output": {"item":out,"count":1}
            }));
        }
    };
    add(
        "mat_gate_lattice",
        &["plate_steel", "wire", "quartz", "wire", "plate_steel"],
    );
    add(
        "gate_core_crystal",
        &["mat_gate_lattice", "glass", "quartz"],
    );
    add(
        "gate_dial_crystal",
        &["gate_core_crystal", "circuit", "wire"],
    );
    add(
        "gate_address_card",
        &["gate_dial_crystal", "gate_address_book"],
    );
    add("realm_map", &["gate_address_card", "cloth", "quartz"]);
    for n in 1..=6 {
        let ground = format!("realm_ground_{n}");
        let special = format!("specialty_realm_{n}");
        let harvest = format!("harvest_realm_{n}");
        let ore = format!("ore_chunk_realm_{n}");
        let refined = format!("refined_specialty_{n}");
        let material = format!("mat_realm_{n}");
        add(&harvest, &[&special, "glass"]);
        add(&ore, &[&ground, &ground, "cobble"]);
        add(&refined, &[&ore, &harvest, "coal"]);
        add(&material, &[&refined, "iron_ingot"]);
        add(&format!("realm_trophy_{n}"), &[&material, &ground, "glass"]);
    }
    add(
        "gate_base_camo",
        &[
            "mat_realm_1",
            "mat_realm_2",
            "mat_realm_3",
            "mat_gate_lattice",
        ],
    );
    add(
        "plot_door_relink",
        &[
            "mat_realm_4",
            "mat_realm_5",
            "mat_realm_6",
            "gate_base_camo",
            "gate_dial_crystal",
        ],
    );
    rows
}
