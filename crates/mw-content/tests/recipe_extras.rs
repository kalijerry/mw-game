//! 配方数据里的固定副产物：进机器配方的产出、进可达性推演，合成格配方不收。

use mw_content::survival::reachable_from;
use mw_items::{Catalog, ItemRegistry, RecipeRegistry};

const ITEMS: &str = r#"{"items":[
    {"key":"grit","name":"料","category":"material"},
    {"key":"ore_a","name":"甲","category":"material"},
    {"key":"ore_b","name":"乙","category":"material"},
    {"key":"ore_c","name":"丙","category":"material"}
]}"#;

fn build(recipes: &str) -> Result<(ItemRegistry, RecipeRegistry), mw_items::DataError> {
    let mut catalog = Catalog::default();
    catalog.append(ITEMS, r#"{"recipes":[]}"#)?;
    catalog.apply_overrides(recipes)?;
    catalog.build()
}

#[test]
fn extra_outputs_are_kept_and_reachable() {
    let (items, recipes) = build(
        r#"{"add":[{"id":"sift","station":"hand","inputs":[{"item":"grit","count":4}],
            "output":{"item":"ore_a"},"time_ms":1000,
            "extra":[{"item":"ore_b","count":2},{"item":"ore_c"}]}]}"#,
    )
    .unwrap();
    let extra: Vec<_> = recipes
        .extras("sift")
        .iter()
        .map(|s| (items.get(s.item).key.as_str(), s.count))
        .collect();
    assert_eq!(extra, [("ore_b", 2), ("ore_c", 1)]);
    let have = reachable_from(&items, &recipes, ["grit"], |_| true).unwrap();
    assert!(have.contains("ore_b") && have.contains("ore_c"));
}

#[test]
fn grid_recipes_reject_extra_outputs() {
    let bad = build(
        r#"{"add":[{"id":"bad","output":{"item":"ore_a"},"shapeless":["grit"],
            "extra":[{"item":"ore_b"}]}]}"#,
    );
    assert!(bad.is_err());
}
