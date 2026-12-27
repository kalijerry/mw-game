//! 氚的增殖：点火后用等离子打锂靶，比直接从卤水提得多。

#[test]
fn breeding_needs_a_running_ring_and_yields_more() {
    let book = mw_content::station_book().unwrap();
    let takes = |key: &str| {
        book.fluids()
            .iter()
            .filter(|r| r.fluids_out.iter().any(|(k, _)| k == "fusion_feed_b"))
            .find(|r| r.fluids_in.iter().chain(&r.items_in).any(|(k, _)| k == key))
            .unwrap()
    };
    let direct = takes("lithium_brine");
    let bred = takes("lithium_target");
    assert!(bred.fluids_in.iter().any(|(k, _)| k == "hot_plasma"));
    let brine_per_batch = |ml: u32| f64::from(ml);
    // 一个靶用 500 毫升卤水压成；直接提取同样多的卤水只出一份。
    let direct_per_brine =
        brine_per_batch(direct.fluids_out[0].1) / brine_per_batch(direct.fluids_in[0].1);
    let bred_per_brine = brine_per_batch(bred.fluids_out[0].1) / 500.0;
    assert!(bred_per_brine >= direct_per_brine * 2.0);
}
