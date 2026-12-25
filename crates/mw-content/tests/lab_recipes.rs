//! 基因实验室耗材配方覆盖：确保耐温/耐湿驯化剂、蜂蜜、果泥、骨粉、生物质与三大菌种都有自然获取来源。

#[test]
fn lab_supply_and_bootstrap_items_have_hand_recipes() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let expected = [
        "honey",
        "fruit_puree",
        "bone_meal",
        "strain_yeast",
        "strain_enzyme",
        "strain_culture",
        "biomass",
        "acclimation_temp",
        "acclimation_humid",
    ];
    for key in expected {
        assert!(items.id(key).is_some(), "缺少已登记物品 {key}");
        let id = format!("shardm_lab_{key}");
        let found = recipes.get(&id);
        assert!(found.is_some(), "缺少实验室配方 {id}");
        let recipe = found.unwrap();
        assert_eq!(items.get(recipe.output.item).key, key);
    }
}
