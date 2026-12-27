//! 二氧化碳副产链：脱碳留气，干冰和纯碱各有用处，装满能放空。

use serde_json::Value;

const CARBON: &str = include_str!("../data/topics/carbon_dioxide.json");

#[test]
fn captured_carbon_has_somewhere_to_go() {
    let file: Value = serde_json::from_str(CARBON).unwrap();
    let recipes = file["fluid_recipes"].as_array().unwrap();
    let takes = |kind: &str, key: &str| {
        recipes
            .iter()
            .filter(|r| r[kind].to_string().contains(&format!("\"{key}\"")))
            .count()
    };
    assert_eq!(takes("outputs", "carbon_dioxide"), 1);
    assert_eq!(takes("inputs", "carbon_dioxide"), 2);
    assert_eq!(takes("items", "dry_ice"), 2);
    assert!(file["flare"].to_string().contains("carbon_dioxide"));
}
