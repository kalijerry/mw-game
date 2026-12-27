//! 催化炼制：每样出料都有下一步，重整油在调汽油和分芳烃之间二选一。

use serde_json::Value;

const CATALYTIC: &str = include_str!("../data/topics/catalytic.json");
const SHELL: &str = include_str!("../data/shell_chem.json");
const POLYMER: &str = include_str!("../data/polymer_chem.json");
const POWER: &str = include_str!("../data/power_shard.json");

fn recipes(text: &str) -> Vec<Value> {
    let file: Value = serde_json::from_str(text).unwrap();
    file["fluid_recipes"].as_array().unwrap().clone()
}

fn takes(recipe: &Value, fluid: &str) -> bool {
    let inputs = recipe["inputs"].as_array().unwrap();
    inputs.iter().any(|i| i[0] == fluid)
}

#[test]
fn every_new_fluid_is_used_somewhere() {
    let all = [recipes(CATALYTIC), recipes(SHELL), recipes(POLYMER)].concat();
    let file: Value = serde_json::from_str(CATALYTIC).unwrap();
    for fluid in file["fluids"].as_array().unwrap() {
        let fluid = fluid.as_str().unwrap();
        let burned = POWER.contains(&format!("\"{fluid}\":"));
        assert!(burned || all.iter().any(|r| takes(r, fluid)), "{fluid}");
    }
    let reformate = all.iter().filter(|r| takes(r, "reformate")).count();
    assert!(reformate >= 2);
}

#[test]
fn severe_cracking_trades_gasoline_for_olefins_and_more_catalyst() {
    let all = recipes(CATALYTIC);
    let find = |key: &str| all.iter().find(|r| r["key"] == key).expect(key);
    let ml = |key: &str, fluid: &str| {
        let outputs = find(key)["outputs"].as_array().unwrap();
        let hit = outputs.iter().find(|o| o[0] == fluid).expect(fluid);
        hit[1].as_u64().unwrap()
    };
    let (mild, severe) = ("split_cat_vapor", "split_severe_cat_vapor");
    assert!(ml(mild, "cat_gasoline") > ml(severe, "cat_gasoline"));
    assert!(ml(mild, "propylene") < ml(severe, "propylene"));
    let catalyst = |key: &str| find(key)["items"][0][1].as_u64().unwrap();
    assert!(catalyst("catalytic_crack") < catalyst("catalytic_crack_severe"));
}
