//! 织造研究没做完时，三张台放不下去。
#![cfg(feature = "magic")]

use mw_runtime::action::PlaceGate;

#[test]
fn textile_stations_wait_for_weaving_research() {
    let team = mw_packs::TeamView::default();
    let rules = mw_packs::PlaceRules::new(Some(&team), None);
    for block in ["sewing_table", "enrich_table", "dye_vat"] {
        assert_eq!(
            rules.blocked(1, block),
            Some("需要先完成研究：织造"),
            "{block}"
        );
    }
}

#[test]
fn charger_waits_for_wand_research() {
    let team = mw_packs::TeamView::default();
    let rules = mw_packs::PlaceRules::new(Some(&team), None);
    assert!(rules
        .blocked(1, "essence_charger")
        .is_some_and(|why| why.starts_with("需要先完成研究")));
}
