//! 塑料、树脂和耐热膜做出来都有后续配方要用。

#[test]
fn every_polymer_item_is_an_ingredient_somewhere() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for key in [
        "sheet_polyethylene",
        "tube_polypropylene",
        "pane_polycarbonate",
        "epoxy_resin",
        "glass_fiber",
        "glass_fiber_sheet",
    ] {
        let id = items.id(key).unwrap();
        let used = recipes
            .all()
            .iter()
            .any(|r| r.ingredients().iter().any(|s| s.item == id));
        assert!(used, "{key} 没有用处");
    }
}

fn needs_film(recipes: &[serde_json::Value], coil: &str) {
    let film = |i: &serde_json::Value| i["item"] == "polyimide_film";
    let made: Vec<_> = recipes
        .iter()
        .filter(|r| r["output"]["item"] == coil)
        .collect();
    assert!(!made.is_empty(), "{coil} 没有配方");
    for r in made {
        let inputs = r["inputs"].as_array().unwrap();
        assert!(inputs.iter().any(film), "{coil} 没用耐热膜");
    }
}

#[test]
fn top_tier_coils_need_the_heat_resistant_film() {
    let recipes = mw_content::endgame_recipes::endgame_recipes().unwrap();
    needs_film(&recipes, "catalyst_forge_coil_t6");
    needs_film(&recipes, "catalyst_forge_coil_t7");
}
