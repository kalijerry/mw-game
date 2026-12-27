//! 酸、碱、氨与硝酸：从世界里的原料走得到每一种成品，几处原有工序确实要吃酸。

use mw_content::survival::{reachable_with_fluids, RAW};

#[test]
fn every_acid_chain_product_is_reachable_from_world_materials() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW.split_whitespace();
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw, |_| true).unwrap();
    for f in [
        "sulfur_dioxide",
        "sulfuric_acid",
        "ammonia",
        "nitric_acid",
        "spent_acid",
    ] {
        assert!(fluids.contains(f), "做不出 {f}");
    }
    for k in ["fertilizer", "nitro_compound", "tnt", "control_board_t3"] {
        assert!(have.contains(k), "做不出 {k}");
    }
}

#[test]
fn without_the_chemical_reactor_there_is_no_acid_or_etched_board() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW.split_whitespace();
    let not_reactor = |s: &str| s != "chem_controller";
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw, not_reactor).unwrap();
    for f in ["sulfuric_acid", "ammonia", "nitric_acid"] {
        assert!(!fluids.contains(f), "{f} 不该有别的来路");
    }
    assert!(!have.contains("nitro_compound"));
}

#[test]
fn board_etching_takes_acid_and_leaves_spent_acid() {
    let book = mw_content::station_book().unwrap();
    let etch = book
        .fluids()
        .iter()
        .find(|r| r.items_out.iter().any(|(i, _)| i == "control_board_t3"))
        .unwrap();
    assert_eq!(etch.fluids_in, [("sulfuric_acid".to_owned(), 250)]);
    assert_eq!(etch.fluids_out, [("spent_acid".to_owned(), 250)]);
}
