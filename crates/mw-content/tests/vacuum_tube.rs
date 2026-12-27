//! 电气时代的电子料：四档控制板、库存传感器和阈值开关要真空管。

#[test]
fn electric_control_parts_need_vacuum_tubes() {
    let (items, recipes) = mw_content::default_items().unwrap();
    assert!(!recipes.makers(items.id("vacuum_tube").unwrap()).is_empty());
    for key in ["sensor_stock", "threshold_switch"] {
        let makers = recipes.makers(items.id(key).unwrap());
        assert!(!makers.is_empty(), "{key} 没有配方");
        for r in makers {
            assert!(
                r.ingredients()
                    .iter()
                    .any(|s| items.get(s.item).key == "vacuum_tube"),
                "{}",
                r.id
            );
        }
    }
    let book = mw_content::station_book().unwrap();
    let board = book
        .fluids()
        .iter()
        .find(|r| r.items_out.iter().any(|(i, _)| i == "control_board_t4"))
        .unwrap();
    assert!(board.items_in.iter().any(|(i, _)| i == "vacuum_tube"));
}
