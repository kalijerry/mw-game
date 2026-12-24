//! 鱼塘、培养缸、基因设备和温室在工作台做得出来。

#[test]
fn bio_parts_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "fish_trap",
        "fish_pond_t1",
        "fish_pond_t3",
        "sap_tap",
        "rain_catcher",
        "nursery_t2",
        "composter",
        "feast_table",
        "dining_table",
        "cabinet",
        "farm_frame",
        "apiary_wood",
        "culture_medium",
        "ferment_vat",
        "incubator_t2",
        "culture_vat_t3",
        "sampler_t2",
        "gene_bank_t2",
        "injector_t2",
        "acclimator_t3",
        "greenhouse_t3",
        "greenhouse_t4",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
