//! 机器面件、过滤卡、调度件和同频存储都能在工作台做出来。

#[test]
fn control_parts_can_be_crafted() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "cover_push_t0",
        "cover_push_t1",
        "cover_push_t2",
        "cover_push_t3",
        "cover_pump_t0",
        "cover_pump_t1",
        "cover_pump_t2",
        "cover_pump_t3",
        "cover_meter",
        "cover_signal",
        "cover_switch",
        "cover_readout",
        "filter_card",
        "filter_card_wide",
        "filter_card_snapshot",
        "route_node",
        "route_desk_block",
        "route_remote_orderer",
        "dispatch_disk",
        "freq_chest",
        "freq_pouch",
        "container_lock",
        "wrench",
    ] {
        let id = items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
