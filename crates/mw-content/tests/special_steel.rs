//! 特种钢：脱气比普通钢水贵，只换来硅钢和轴承钢的好处；控轧比热轧费水费时。

use serde_json::Value;

const STEEL: &str = include_str!("../data/topics/special_steel.json");

fn find(key: &str) -> Value {
    let file: Value = serde_json::from_str(STEEL).unwrap();
    let recipes = file["fluid_recipes"].as_array().unwrap();
    recipes.iter().find(|r| r["key"] == key).expect(key).clone()
}

#[test]
fn degassing_is_costly_and_controlled_rolling_takes_longer() {
    let degas = find("vacuum_degas_steel");
    assert!(degas["energy"].as_u64().unwrap() >= 1600);
    assert_eq!(degas["item_outputs"][0][0], "refining_slag");
    let (hot, slow) = (find("hot_roll_slab"), find("controlled_roll_slab"));
    assert!(slow["time_ms"].as_u64() > hot["time_ms"].as_u64());
    assert_eq!(hot["item_outputs"][0][0], "plate_steel");
    assert_eq!(slow["item_outputs"][0][0], "pipeline_plate");
}
