//! 版本差异里的“任选几件”。

use mw_items::Catalog;

fn catalog() -> Catalog {
    let items: Vec<String> = ["a", "b", "c", "d", "out"]
        .iter()
        .map(|k| {
            format!(r#"{{"key":"{k}","name":"{k}","category":"tool","max_stack":1,"color":0}}"#)
        })
        .collect();
    let items = format!(r#"{{"items":[{}]}}"#, items.join(","));
    let mut catalog = Catalog::default();
    catalog.append(&items, r#"{"recipes":[]}"#).unwrap();
    catalog
}

fn add(choose: usize, list: &str) -> String {
    format!(
        r#"{{"add":[{{"id":"r","output":{{"item":"out"}},"shapeless":[{list}],"choose":{choose}}}]}}"#
    )
}

#[test]
fn every_combination_becomes_a_recipe() {
    let mut c = catalog();
    c.apply_overrides(&add(3, r#""a","b","c","d""#)).unwrap();
    let (items, recipes) = c.build().unwrap();
    let out = items.id("out").unwrap();
    let mut made: Vec<Vec<String>> = recipes
        .makers(out)
        .iter()
        .map(|r| {
            r.ingredients()
                .iter()
                .map(|s| items.get(s.item).key.clone())
                .collect()
        })
        .collect();
    made.sort();
    let want = [
        ["a", "b", "c"],
        ["a", "b", "d"],
        ["a", "c", "d"],
        ["b", "c", "d"],
    ];
    assert_eq!(made, want.map(|w| w.map(String::from).to_vec()));
    assert!(recipes.get("r.1").is_some());
}

#[test]
fn bad_choices_are_rejected() {
    for bad in [add(0, r#""a""#), add(3, r#""a","b""#), add(1, r#""a","a""#)] {
        assert!(catalog().apply_overrides(&bad).is_err(), "{bad}");
    }
}
