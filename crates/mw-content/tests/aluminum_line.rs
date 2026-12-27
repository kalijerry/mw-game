//! 单机铝线：铝从铝土矿经溶出、焙烧、电解一步步做出来，黏土不能直接出铝。

#[test]
fn aluminum_comes_from_bauxite_through_three_machines() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let book = mw_content::station_book().unwrap();
    let digest = book
        .fluids()
        .iter()
        .find(|r| r.items_out.iter().any(|(i, _)| i == "alum_liquor"))
        .unwrap();
    assert_eq!(digest.station, "mixer_t2");
    assert!(digest.items_in.iter().any(|(i, _)| i == "ore_bauxite"));
    assert!(recipes
        .makers(items.id("alumina").unwrap())
        .iter()
        .any(|r| r.station == "furnace_t2"
            && r.ingredients()
                .iter()
                .all(|s| items.get(s.item).key == "alum_liquor")));
    let molten: Vec<_> = book
        .fluids()
        .iter()
        .filter(|r| r.fluids_out.iter().any(|(f, _)| f == "molten_aluminum"))
        .filter(|r| r.fluids_in.is_empty())
        .collect();
    // 电解是铝水的唯一来源（熔化铝锭除外），进料里要有氧化铝。
    for r in molten
        .iter()
        .filter(|r| !r.items_in.iter().any(|(i, _)| i == "ingot_aluminum"))
    {
        assert!(
            r.items_in.iter().any(|(i, _)| i == "alumina"),
            "{}",
            r.station
        );
    }
}
