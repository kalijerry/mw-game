//! 锻造台、切石机与织布机交互视图状态模型的确定性集成测试。

use mw_ui::craft_station_view::{
    CraftStationError, LoomViewState, SmithingMode, SmithingSlotKind, SmithingStationState,
    StationSlotEntry, StonecutterOutput, StonecutterViewState, MAX_LOOM_LAYERS,
};

#[test]
fn smithing_three_slots_preview_and_mode_switch() {
    let mut state = SmithingStationState::default();
    assert_eq!(state.preview().mode, SmithingMode::Upgrade);
    assert_eq!(
        state.take(SmithingSlotKind::Gear),
        Err(CraftStationError::EmptySlot)
    );

    let bad = StationSlotEntry::new("base:alloy_ingot", 0, "防火合金锭");
    assert_eq!(
        state.put(SmithingSlotKind::Material, bad),
        Err(CraftStationError::ZeroQuantity)
    );

    let p0 = state.preview();
    assert!(!p0.ready);
    assert_eq!(
        p0.missing_slots,
        vec![
            SmithingSlotKind::Template,
            SmithingSlotKind::Gear,
            SmithingSlotKind::Material,
        ]
    );

    state
        .put(
            SmithingSlotKind::Template,
            StationSlotEntry::new("base:upgrade_template", 1, "升阶模板"),
        )
        .unwrap();
    let mut gear = StationSlotEntry::new("base:deep_pickaxe", 1, "星辰镐");
    gear.durability_pct = Some(120);
    gear.affix_count = 3;
    state.put(SmithingSlotKind::Gear, gear).unwrap();
    state
        .put(
            SmithingSlotKind::Material,
            StationSlotEntry::new("base:alloy_ingot", 1, "防火合金锭"),
        )
        .unwrap();

    let p1 = state.preview();
    assert!(p1.ready);
    assert!(p1.missing_slots.is_empty());
    assert_eq!(p1.affix_count, 3);
    assert_eq!(p1.keeps_durability_pct, Some(100));
    assert_eq!(p1.keeps_custom_name.as_deref(), Some("星辰镐"));
    assert_eq!(p1.mode, SmithingMode::Upgrade);
    assert_eq!(
        p1.result_label.as_deref(),
        Some("星辰镐 [upgrade + 防火合金锭]")
    );

    state.toggle_mode();
    let p2 = state.preview();
    assert_eq!(p2.mode, SmithingMode::Trim);
    assert_eq!(
        p2.result_label.as_deref(),
        Some("星辰镐 [trim + 防火合金锭]")
    );

    let taken = state.take(SmithingSlotKind::Gear).unwrap();
    assert_eq!(taken.item_id, "base:deep_pickaxe");
    assert!(!state.preview().ready);

    state.clear();
    assert_eq!(state.slot(SmithingSlotKind::Template), None);
    assert_eq!(state.slot(SmithingSlotKind::Gear), None);
    assert_eq!(state.slot(SmithingSlotKind::Material), None);
}

#[test]
fn stonecutter_filter_bounds_and_batch_preview() {
    let outputs = vec![
        StonecutterOutput {
            output_id: "base:stone_slab".into(),
            label: "石台阶板".into(),
            yield_per_input: 2,
        },
        StonecutterOutput {
            output_id: "base:stone_brick".into(),
            label: "石砖".into(),
            yield_per_input: 1,
        },
        StonecutterOutput {
            output_id: "base:stone_wall".into(),
            label: "石墙".into(),
            yield_per_input: 1,
        },
    ];
    let mut state = StonecutterViewState::new(outputs);
    assert_eq!(state.preview(), None);
    assert_eq!(
        state.select(3),
        Err(CraftStationError::IndexOutOfBounds { index: 3, len: 3 })
    );

    state.set_input(Some(StationSlotEntry::new("base:stone", 8, "圆石")));
    assert_eq!(state.set_batch_count(99), 8);

    state.set_filter("  SLAB ");
    assert_eq!(state.filtered_indices(), vec![0]);
    assert_eq!(
        state.select(1),
        Err(CraftStationError::IndexOutOfBounds { index: 1, len: 1 })
    );
    state.select(0).unwrap();

    let preview = state.preview().unwrap();
    assert_eq!(preview.output_id, "base:stone_slab");
    assert_eq!(preview.input_consumed, 8);
    assert_eq!(preview.total_output, 16);

    state.set_batch_count(3);
    assert_eq!(state.preview().unwrap().total_output, 6);

    state.set_batch_count(0);
    assert_eq!(state.preview(), None);

    state.set_batch_count(2);
    state.set_filter("brick");
    assert_eq!(state.filtered_indices(), vec![1]);
    assert_eq!(state.preview().unwrap().output_id, "base:stone_brick");
    state.set_filter("nonexistent");
    assert_eq!(state.preview(), None);
}

#[test]
fn loom_layer_stack_limit_and_errors() {
    let patterns = vec!["stripe".into(), "diamond".into(), "border".into()];
    let mut state = LoomViewState::new(patterns);

    assert_eq!(
        state.select_pattern(3),
        Err(CraftStationError::IndexOutOfBounds { index: 3, len: 3 })
    );
    assert_eq!(state.pop_layer(), Err(CraftStationError::EmptySlot));
    assert_eq!(
        state.apply_selected_layer(),
        Err(CraftStationError::EmptySlot)
    );

    state.set_base_color(Some("white".into()));
    state.set_dye(Some("blue".into()));
    state.select_pattern(0).unwrap();
    assert!(state.preview().can_apply);

    for i in 0..MAX_LOOM_LAYERS {
        state.select_pattern(i % 3).unwrap();
        let count = state.apply_selected_layer().unwrap();
        assert_eq!(count, i + 1);
    }

    assert_eq!(state.preview().layers.len(), MAX_LOOM_LAYERS);
    assert_eq!(state.preview().remaining_layers, 0);
    assert!(!state.preview().can_apply);
    assert_eq!(
        state.apply_selected_layer(),
        Err(CraftStationError::MaxLayersReached {
            max: MAX_LOOM_LAYERS
        })
    );

    let popped = state.pop_layer().unwrap();
    assert_eq!(popped.pattern_id, "border");
    assert_eq!(popped.dye_id, "blue");
    assert_eq!(state.preview().remaining_layers, 1);

    while state.pop_layer().is_ok() {}
    assert!(state.preview().layers.is_empty());
    assert_eq!(state.preview().remaining_layers, MAX_LOOM_LAYERS);
}
