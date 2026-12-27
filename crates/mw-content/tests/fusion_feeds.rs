//! 聚变环要的两种料，得从世界里的原料一步步做得出来。

use mw_content::survival::{reachable_with_fluids, HOME_RAW};

#[test]
fn fusion_feeds_are_reachable_from_home_resources() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = HOME_RAW.split_whitespace();
    let (_, fluids) = reachable_with_fluids(&items, &recipes, raw, |_| true).unwrap();
    for feed in ["fusion_feed_a", "fusion_feed_b"] {
        assert!(fluids.contains(feed), "做不出 {feed}");
    }
}

#[test]
fn each_fusion_feed_needs_an_intermediate_step() {
    let book = mw_content::station_book().unwrap();
    for (feed, step) in [
        ("fusion_feed_a", "heavy_water"),
        ("fusion_feed_b", "lithium_brine"),
    ] {
        let made = book
            .fluids()
            .iter()
            .find(|r| r.fluids_out.iter().any(|(f, _)| f == feed))
            .unwrap();
        assert!(made.fluids_in.iter().any(|(f, _)| f == step), "{feed}");
    }
}

/// 同一台电解机里有黏土和水时要先浸出卤水：配方表里靠前的优先，排到分解水后面就永远轮不上。
#[test]
fn leaching_outranks_splitting_water_on_the_same_electrolyzer() {
    let book = mw_content::station_book().unwrap();
    let rank = |out: &str| {
        book.fluids()
            .iter()
            .position(|r| {
                r.station == "electrolyzer_t4" && r.fluids_out.iter().any(|(f, _)| f == out)
            })
            .unwrap()
    };
    assert!(rank("lithium_brine") < rank("hydrogen"));
}
