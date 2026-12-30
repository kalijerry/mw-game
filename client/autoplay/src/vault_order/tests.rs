//! `vault_order` 单元测试：核对平地两层选址与轻量版订单前置任务对齐。

use super::{
    find_flat_vault_origin, has_bottom_floor, is_flat_vault_site, layout, BEFORE_ORDER, ORDER_QUEST,
};
use mw_world::BlockPos;
use serde_json::Value;

#[test]
fn flat_ground_accepts_two_layer_vault_line_without_requiring_solid_lower_row() {
    let origin = BlockPos::new(10, 65, -4);
    let is_solid = |p: BlockPos| p.y < 65;
    let is_wet = |_p: BlockPos| false;

    assert!(has_bottom_floor(origin, is_solid));
    assert!(is_flat_vault_site(origin, is_solid, is_wet));
    assert_eq!(
        find_flat_vault_origin(&[origin], is_solid, is_wet),
        Some(origin)
    );
}

#[test]
fn rejects_missing_bottom_floor_blocked_upper_cell_and_wet_cell() {
    let origin = BlockPos::new(10, 65, -4);
    let hole = origin.offset([2, -1, 0]);
    assert!(!is_flat_vault_site(
        origin,
        |p| p.y < 65 && p != hole,
        |_| false
    ));

    let upper_block = origin.offset([1, 1, 0]);
    assert!(has_bottom_floor(origin, |p| p.y < 65 || p == upper_block));
    assert!(!is_flat_vault_site(
        origin,
        |p| p.y < 65 || p == upper_block,
        |_| false
    ));

    let wet_upper = origin.offset([2, 1, 0]);
    assert!(!is_flat_vault_site(
        origin,
        |p| p.y < 65,
        |p| p == wet_upper
    ));

    let fallback = origin.offset([0, 0, 2]);
    let picked = find_flat_vault_origin(
        &[origin, fallback],
        |p| p.y < 65 || p == upper_block,
        |_| false,
    );
    assert_eq!(picked, Some(fallback));
    assert_eq!(layout(fallback).len(), 6);
}

#[test]
fn before_order_matches_light_first_order_requires() {
    let raw = include_str!("../../../../crates/mw-packs/data/editions/light/quests/main_1.json");
    let layer: Value = serde_json::from_str(raw).expect("main_1.json 应能解析");
    let quest = layer["quests"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|q| q["id"] == ORDER_QUEST)
        .expect("轻量版主线应包含 light:first_order");
    let requires: Vec<&str> = quest["requires"]
        .as_array()
        .expect("requires 应为数组")
        .iter()
        .map(|v| v.as_str().expect("requires 项应为字符串"))
        .collect();
    assert_eq!(BEFORE_ORDER.as_slice(), requires.as_slice());
}
