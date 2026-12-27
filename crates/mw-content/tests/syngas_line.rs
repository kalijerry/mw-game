//! 合成气与氯碱：甲醇和燃气要补氢，新流体都有下一步，电解盐水同时出碱。

use serde_json::Value;

const SYNGAS: &str = include_str!("../data/topics/syngas.json");
const SHELL: &str = include_str!("../data/shell_chem.json");

fn recipes(text: &str) -> Vec<Value> {
    let file: Value = serde_json::from_str(text).unwrap();
    file["fluid_recipes"].as_array().unwrap().clone()
}

#[test]
fn hydrogen_sets_what_the_syngas_becomes() {
    let all = recipes(SYNGAS);
    let hydrogen = |key: &str| {
        let recipe = all.iter().find(|r| r["key"] == key).expect(key);
        recipe["inputs"][1][1].as_u64().unwrap()
    };
    assert!(hydrogen("methanate_syngas") > hydrogen("synthesize_methanol"));
    let used = all.iter().any(|r| r["inputs"][0][0] == "methanol");
    assert!(used);
}

#[test]
fn electrolysis_gives_chlorine_and_alkali_together() {
    let shell = recipes(SHELL);
    let brine = shell
        .iter()
        .find(|r| r["key"] == "electrolyze_brine")
        .unwrap();
    assert_eq!(brine["outputs"][0][0], "chlorine");
    assert_eq!(brine["item_outputs"][0][0], "lye");
}
