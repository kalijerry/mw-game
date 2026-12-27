//! 做得出来的流体都要有地方去：进某条工序、当发电燃料，或被某个玩法代码直接消耗。

use std::collections::BTreeSet;

use serde_json::Value;

/// 流体工序所在的数据文件。
const DATA: &[&str] = &[
    include_str!("../data/chem1.json"),
    include_str!("../data/shell_chem.json"),
    include_str!("../data/shell_machines.json"),
    include_str!("../data/power_shard.json"),
    include_str!("../data/air_chem.json"),
    include_str!("../data/polymer_chem.json"),
    include_str!("../data/residue_chem.json"),
];

fn walk(v: &Value, made: &mut BTreeSet<String>, used: &mut BTreeSet<String>) {
    match v {
        Value::Object(map) => {
            if map.contains_key("station") {
                names(map.get("inputs"), used);
                names(map.get("outputs"), made);
            }
            if let Some(Value::Object(fuels)) = map.get("fuels") {
                used.extend(fuels.keys().cloned());
            }
            map.values().for_each(|v| walk(v, made, used));
        }
        Value::Array(list) => list.iter().for_each(|v| walk(v, made, used)),
        _ => {}
    }
}

fn names(list: Option<&Value>, out: &mut BTreeSet<String>) {
    for entry in list.and_then(Value::as_array).into_iter().flatten() {
        if let Some(name) = entry.get(0).and_then(Value::as_str) {
            out.insert(name.to_owned());
        }
    }
}

#[test]
fn residue_and_waste_liquids_all_have_somewhere_to_go() {
    let (mut made, mut used) = (BTreeSet::new(), BTreeSet::new());
    for text in DATA {
        walk(&serde_json::from_str(text).unwrap(), &mut made, &mut used);
    }
    for key in [
        "light_oil",
        "bitumen",
        "residue_k1",
        "residue_k2",
        "residue_k3",
        "residue_k4",
        "wax_oil",
        "tar_oil",
        "naphthalene_oil",
        "inert_waste_liquid",
        "plant_oil",
        "fresh_milk",
        "ethanol",
        "biogas",
    ] {
        assert!(used.contains(key), "{key} 没有去处");
    }
}
