//! 锻造台、切石机与织布机视图契约与序列化往返集成测试。

use mw_ui::craft_station_view::{
    CraftStationError, LoomLayer, LoomPreview, LoomViewState, SmithingMode, SmithingPreview,
    SmithingSlotKind, SmithingStationState, StationSlotEntry, StonecutterOutput,
    StonecutterPreview, StonecutterViewState, MAX_LOOM_LAYERS,
};
use serde::{de::DeserializeOwned, Serialize};

fn assert_json_roundtrip<T>(value: &T) -> T
where
    T: Serialize + DeserializeOwned + Clone + PartialEq + std::fmt::Debug,
{
    let cloned = value.clone();
    assert_eq!(&cloned, value);
    let json_a = serde_json::to_string(value).expect("serialize first");
    let decoded: T = serde_json::from_str(&json_a).expect("deserialize");
    assert_eq!(&decoded, value);
    let json_b = serde_json::to_string(&decoded).expect("serialize second");
    assert_eq!(json_a, json_b);
    decoded
}

#[test]
fn smithing_replace_clamp_empty_name_and_mode_toggle() {
    let mut state = SmithingStationState::default();
    assert_eq!(state.preview().mode, SmithingMode::Upgrade);
    assert_eq!(
        state.take(SmithingSlotKind::Template),
        Err(CraftStationError::EmptySlot)
    );
    assert_eq!(
        state.take(SmithingSlotKind::Gear),
        Err(CraftStationError::EmptySlot)
    );
    assert_eq!(
        state.take(SmithingSlotKind::Material),
        Err(CraftStationError::EmptySlot)
    );

    let tpl_old = StationSlotEntry::new("base:trim_template_a", 1, "纹饰模板甲");
    assert_eq!(
        state.put(SmithingSlotKind::Template, tpl_old.clone()),
        Ok(None)
    );
    assert_eq!(state.slot(SmithingSlotKind::Template), Some(&tpl_old));

    // 零数量写入被拒绝且不破坏已有槽位内容
    let zero_tpl = StationSlotEntry::new("base:trim_template_b", 0, "纹饰模板乙");
    assert_eq!(
        state.put(SmithingSlotKind::Template, zero_tpl),
        Err(CraftStationError::ZeroQuantity)
    );
    assert_eq!(state.slot(SmithingSlotKind::Template), Some(&tpl_old));

    // 替换既有槽位返回旧条目
    let tpl_new = StationSlotEntry::new("", 1, "空白标识模板");
    let replaced = state.put(SmithingSlotKind::Template, tpl_new).unwrap();
    assert_eq!(replaced, Some(tpl_old));

    let mut gear = StationSlotEntry::new("base:alloy_cuirass", 1, "赤铜胸甲");
    gear.durability_pct = Some(135);
    gear.affix_count = 2;
    state.put(SmithingSlotKind::Gear, gear).unwrap();

    // 部分就绪时准确列出缺失槽位
    let partial = state.preview();
    assert!(!partial.ready);
    assert_eq!(partial.missing_slots, vec![SmithingSlotKind::Material]);
    assert_eq!(partial.result_label, None);
    assert_eq!(partial.keeps_custom_name, None);

    state
        .put(
            SmithingSlotKind::Material,
            StationSlotEntry::new("base:cobalt_ingot", 2, "钴蓝锭"),
        )
        .unwrap();

    let preview_upgrade = state.preview();
    assert!(preview_upgrade.ready);
    assert_eq!(preview_upgrade.keeps_durability_pct, Some(100));
    assert_eq!(preview_upgrade.affix_count, 2);
    // 模板标识为空时不保留自定义名字段
    assert_eq!(preview_upgrade.keeps_custom_name, None);
    assert_eq!(
        preview_upgrade.result_label.as_deref(),
        Some("赤铜胸甲 [upgrade + 钴蓝锭]")
    );

    state.toggle_mode();
    let preview_trim = state.preview();
    assert_eq!(preview_trim.mode, SmithingMode::Trim);
    assert_eq!(
        preview_trim.result_label.as_deref(),
        Some("赤铜胸甲 [trim + 钴蓝锭]")
    );

    // 填入有效模板标识后保留装备名称
    state
        .put(
            SmithingSlotKind::Template,
            StationSlotEntry::new("base:spire_trim_tpl", 1, "尖塔纹饰模板"),
        )
        .unwrap();
    let named_preview = state.preview();
    assert_eq!(named_preview.keeps_custom_name.as_deref(), Some("赤铜胸甲"));

    let restored: SmithingStationState = assert_json_roundtrip(&state);
    let _: SmithingPreview = assert_json_roundtrip(&named_preview);
    assert_eq!(restored.preview(), named_preview);

    // 往返后再次切换模式回到 Upgrade，清空后回到未就绪
    let mut after = restored;
    after.toggle_mode();
    assert_eq!(after.preview().mode, SmithingMode::Upgrade);
    after.clear();
    assert_eq!(after.slot(SmithingSlotKind::Template), None);
    assert_eq!(after.slot(SmithingSlotKind::Gear), None);
    assert_eq!(after.slot(SmithingSlotKind::Material), None);
    assert!(!after.preview().ready);
}

#[test]
fn stonecutter_empty_input_filter_label_saturating_and_roundtrip() {
    let mut empty = StonecutterViewState::new(Vec::new());
    assert_eq!(empty.preview(), None);
    assert_eq!(
        empty.select(0),
        Err(CraftStationError::IndexOutOfBounds { index: 0, len: 0 })
    );
    assert_eq!(empty.set_batch_count(5), 0);

    let outputs = vec![
        StonecutterOutput {
            output_id: "base:slate_tile".into(),
            label: "板岩方砖".into(),
            yield_per_input: 4,
        },
        StonecutterOutput {
            output_id: "base:slate_pillar".into(),
            label: "板岩柱体".into(),
            yield_per_input: u32::MAX,
        },
        StonecutterOutput {
            output_id: "base:basalt_step".into(),
            label: "玄武岩踏板".into(),
            yield_per_input: 2,
        },
    ];
    let mut state = StonecutterViewState::new(outputs);

    // 零数量输入被忽略，批量归零
    state.set_input(Some(StationSlotEntry::new("base:slate", 0, "板岩")));
    assert_eq!(state.set_batch_count(3), 0);
    assert_eq!(state.preview(), None);

    // 正数量输入自动把批量钳制到至少 1
    let mut input = StationSlotEntry::new("base:slate", 5, "板岩");
    input.durability_pct = Some(150);
    state.set_input(Some(input));
    state.select(1).unwrap();
    let p_sat = state.preview().unwrap();
    assert_eq!(p_sat.input_consumed, 1);
    assert_eq!(p_sat.total_output, u32::MAX);

    // 批量放大时使用饱和乘法，避免溢出
    assert_eq!(state.set_batch_count(4), 4);
    let p_sat_max = state.preview().unwrap();
    assert_eq!(p_sat_max.total_output, u32::MAX);

    // 按中文标签过滤并验证越界与选区失效
    state.set_filter("  玄武岩 ");
    assert_eq!(state.filtered_indices(), vec![2]);
    assert_eq!(state.preview(), None);
    assert_eq!(
        state.select(1),
        Err(CraftStationError::IndexOutOfBounds { index: 1, len: 1 })
    );
    let chosen = state.select(0).unwrap();
    assert_eq!(chosen.output_id, "base:basalt_step");

    let preview = state.preview().unwrap();
    assert_eq!(preview.input_consumed, 4);
    assert_eq!(preview.total_output, 8);

    let restored: StonecutterViewState = assert_json_roundtrip(&state);
    let _: StonecutterPreview = assert_json_roundtrip(&preview);
    assert_eq!(restored.preview(), Some(preview));

    // 清空输入后预览为空且批量钳制到 0
    let mut cleared = restored;
    cleared.set_input(None);
    assert_eq!(cleared.preview(), None);
    assert_eq!(cleared.set_batch_count(2), 0);
}

#[test]
fn loom_rejection_order_six_layer_cap_lifo_and_roundtrip() {
    assert_eq!(MAX_LOOM_LAYERS, 6);
    let patterns = vec![
        "stripe".to_string(),
        "chevron".to_string(),
        "diamond".to_string(),
        "border".to_string(),
    ];
    let mut state = LoomViewState::new(patterns);

    // 空图案列表与越界索引
    let mut no_pat = LoomViewState::new(Vec::new());
    assert_eq!(
        no_pat.select_pattern(0),
        Err(CraftStationError::IndexOutOfBounds { index: 0, len: 0 })
    );
    assert_eq!(
        state.select_pattern(4),
        Err(CraftStationError::IndexOutOfBounds { index: 4, len: 4 })
    );
    assert_eq!(state.pop_layer(), Err(CraftStationError::EmptySlot));

    // 缺少染料 / 图案 / 底色（以及空字符串）均被拒绝
    assert_eq!(
        state.apply_selected_layer(),
        Err(CraftStationError::EmptySlot)
    );
    state.set_dye(Some(String::new()));
    assert_eq!(
        state.apply_selected_layer(),
        Err(CraftStationError::EmptySlot)
    );
    state.set_dye(Some("indigo".into()));
    assert_eq!(
        state.apply_selected_layer(),
        Err(CraftStationError::EmptySlot)
    );
    state.select_pattern(0).unwrap();
    state.set_base_color(Some(String::new()));
    assert!(!state.preview().can_apply);
    assert_eq!(
        state.apply_selected_layer(),
        Err(CraftStationError::EmptySlot)
    );

    state.set_base_color(Some("ivory".into()));
    assert!(state.preview().can_apply);

    // 依次叠满 6 层并记录期望顺序
    let dyes = ["indigo", "ochre", "moss", "crimson", "cobalt", "slate"];
    let mut expected = Vec::new();
    for (idx, dye) in dyes.iter().enumerate() {
        let pat_idx = idx % 4;
        let pat_name = state.select_pattern(pat_idx).unwrap().to_string();
        state.set_dye(Some((*dye).to_string()));
        assert_eq!(state.apply_selected_layer(), Ok(idx + 1));
        expected.push(LoomLayer {
            pattern_id: pat_name,
            dye_id: (*dye).to_string(),
        });
        assert_eq!(
            state.preview().remaining_layers,
            MAX_LOOM_LAYERS - (idx + 1)
        );
    }

    let full_preview = state.preview();
    assert_eq!(full_preview.layers, expected);
    assert_eq!(full_preview.remaining_layers, 0);
    assert!(!full_preview.can_apply);

    // 满 6 层时往返序列化仍保持拒绝第 7 层
    let mut restored: LoomViewState = assert_json_roundtrip(&state);
    let _: LoomPreview = assert_json_roundtrip(&full_preview);
    let _: LoomLayer = assert_json_roundtrip(&expected[0]);
    assert_eq!(
        restored.apply_selected_layer(),
        Err(CraftStationError::MaxLayersReached {
            max: MAX_LOOM_LAYERS
        })
    );

    // 逐层弹出满足后进先出，弹出后恢复可继续叠加状态
    let top = restored.pop_layer().unwrap();
    assert_eq!(top, expected.pop().unwrap());
    assert_eq!(restored.preview().remaining_layers, 1);
    assert!(restored.preview().can_apply);
    while let Some(want) = expected.pop() {
        assert_eq!(restored.pop_layer(), Ok(want));
    }
    assert_eq!(restored.pop_layer(), Err(CraftStationError::EmptySlot));
    assert_eq!(restored.preview().remaining_layers, MAX_LOOM_LAYERS);
}
