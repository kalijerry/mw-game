//! 配方差异：删、换、加，以及对不上时整份拒绝。

use mw_items::Catalog;

const ITEMS: &str = r#"{"items":[
  {"key":"ore","name":"矿","category":"material","stack":64},
  {"key":"ingot","name":"锭","category":"material","stack":64}
]}"#;

fn catalog() -> Catalog {
    let mut c = Catalog::default();
    let recipes = r#"{"recipes":[
      {"id":"a","output":{"item":"ingot"},"shapeless":["ore"]},
      {"id":"b","output":{"item":"ore"},"shapeless":["ingot"]}
    ]}"#;
    c.append(ITEMS, recipes).unwrap();
    c
}

fn ids(c: Catalog) -> Vec<String> {
    let (_, recipes) = c.build().unwrap();
    recipes.all().iter().map(|r| r.id.clone()).collect()
}

#[test]
fn replace_keeps_position_remove_and_add_apply() {
    let mut c = catalog();
    c.apply_overrides(
        r#"{"replace":[{"id":"a","output":{"item":"ingot","count":2},"shapeless":["ore"]}],
            "add":[{"id":"c","output":{"item":"ore"},"shapeless":["ore"]}]}"#,
    )
    .unwrap();
    let (_, recipes) = c.build().unwrap();
    assert_eq!(recipes.all()[0].id, "a");
    assert_eq!(recipes.all()[0].output.count, 2);
    assert_eq!(recipes.all()[2].id, "c");

    let mut c = catalog();
    c.apply_overrides(r#"{"remove":["a"]}"#).unwrap();
    assert_eq!(ids(c), ["b"]);
}

#[test]
fn mismatch_rejects_the_whole_file() {
    for bad in [
        r#"{"remove":["a","missing"]}"#,
        r#"{"remove":["a"],"replace":[{"id":"zz","output":{"item":"ore"},"shapeless":["ore"]}]}"#,
        r#"{"remove":["a"],"add":[{"id":"b","output":{"item":"ore"},"shapeless":["ore"]}]}"#,
        r#"{"remove":["a","a"]}"#,
        r#"{"removed":["a"]}"#,
    ] {
        let mut c = catalog();
        assert!(c.apply_overrides(bad).is_err(), "{bad}");
        assert_eq!(ids(c), ["a", "b"], "{bad}");
    }
}
