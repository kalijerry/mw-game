//! 橡胶进主线：四档电缆要橡胶绝缘，单机路线从原油做得出橡胶。

use mw_content::survival::{reachable_with_fluids, HOME_RAW};

#[test]
fn tier_four_cable_needs_rubber() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let makers = recipes.makers(items.id("cable_t4").unwrap());
    assert!(!makers.is_empty());
    for r in makers {
        assert!(r
            .ingredients()
            .iter()
            .any(|s| items.get(s.item).key == "plate_rubber"));
    }
}

#[test]
fn single_machines_turn_crude_oil_into_rubber_without_the_refinery() {
    let (items, recipes) = mw_content::default_items().unwrap();
    // 不许用整座炼化厂和塔，也不许用树脂慢做的手工路。
    let raw = HOME_RAW.split_whitespace();
    let (_, fluids) = reachable_with_fluids(&items, &recipes, raw, |station| {
        !station.starts_with("tower") && !station.starts_with("refinery")
    })
    .unwrap();
    assert!(fluids.contains("naphtha"), "单机分不出石脑油");
    let book = mw_content::station_book().unwrap();
    assert!(book.fluids().iter().any(|r| r.station == "mixer_t2"
        && r.fluids_in.iter().any(|(f, _)| f == "naphtha")
        && r.items_out.iter().any(|(i, _)| i == "plate_rubber")));
}
