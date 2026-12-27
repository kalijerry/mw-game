//! 石油主线：原油先脱盐才进四档塔，轻油脱硫成柴油，重油做润滑脂。

/// 测试读内置的壳化工表原文。
const SHELL_CHEM_JSON: &str = include_str!("../data/shell_chem.json");

#[test]
fn each_cut_of_the_tier_four_tower_has_a_next_step() {
    let chem: serde_json::Value = serde_json::from_str(SHELL_CHEM_JSON).unwrap();
    let recipes = chem["fluid_recipes"].as_array().unwrap();
    let find = |key: &str| recipes.iter().find(|r| r["key"] == key).expect(key);
    let tower = find("tower_collect_4");
    assert_eq!(tower["inputs"][0][0], find("desalt_crude")["outputs"][0][0]);
    let takes = |fluid: &str| {
        recipes.iter().any(|r| {
            r["inputs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i[0] == fluid)
        })
    };
    for cut in ["light_gas", "naphtha", "light_oil", "heavy_oil"] {
        assert!(takes(cut), "{cut}");
    }
    assert_eq!(
        find("blend_grease")["item_outputs"][0][0],
        "lubricating_grease"
    );
}
