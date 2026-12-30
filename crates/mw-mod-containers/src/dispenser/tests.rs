//! 发射器与投掷器容器规则测试。

use super::*;
use crate::hopper::port;
use crate::{lock_slots, Access, Chest, Containers};
use mw_items::{Catalog, ItemStack};
use std::sync::Arc;

fn items() -> Arc<mw_items::ItemRegistry> {
    let data = r#"{
        "items": [
            {"key": "stone", "name": "石头", "category": "block", "max_stack": 64},
            {"key": "bucket", "name": "空桶", "category": "tool", "max_stack": 1},
            {"key": "bucket_water", "name": "水桶", "category": "tool", "max_stack": 1},
            {"key": "arrow_flint", "name": "燧石箭", "category": "other", "max_stack": 64}
        ],
        "recipes": []
    }"#;
    let mut cat = Catalog::default();
    cat.append(data, data).unwrap();
    Arc::new(cat.build().unwrap().0)
}

#[test]
fn emitter_names_offsets_ports_and_lock_slots_match_facing6() {
    let offsets = [
        ("", [0, 0, -1]),
        (":east", [1, 0, 0]),
        (":south", [0, 0, 1]),
        (":west", [-1, 0, 0]),
        (":up", [0, 1, 0]),
        (":down", [0, -1, 0]),
    ];
    for (suffix, expected) in offsets {
        let disp = format!("base:dispenser{suffix}");
        let drop = format!("base:dropper{suffix}");
        assert!(is_dispenser(&disp));
        assert!(!is_dropper(&disp));
        assert!(is_emitter(&disp));
        assert!(is_dropper(&drop));
        assert!(!is_dispenser(&drop));
        assert!(is_emitter(&drop));
        assert_eq!(facing_offset(&disp), Some(expected));
        assert_eq!(facing_offset(&drop), Some(expected));
        assert_eq!(port(&disp), Some(Port::Store));
        assert_eq!(port(&drop), Some(Port::Store));
        assert_eq!(lock_slots(&disp), Some(EMITTER_SLOTS));
        assert_eq!(lock_slots(&drop), Some(EMITTER_SLOTS));
    }
    assert_eq!(facing_offset("base:stone"), None);
    assert!(!is_emitter("base:chest"));
}

#[test]
fn dropper_pushes_one_item_respects_full_and_locks() {
    let reg = items();
    let stone = reg.id("stone").unwrap();
    let mut containers = Containers::new(reg.clone());
    let src_pos = [1_000_000_000_i64, 64, -2_000_000_000];
    let dst_pos = [1_000_000_000_i64, 65, -2_000_000_000];

    let mut src = Chest::new(EMITTER_SLOTS, reg.clone());
    src.slots[2] = Some(ItemStack::new(stone, 3));
    containers.insert(src_pos, src);

    let dst = Chest::new(1, reg.clone());
    containers.insert(dst_pos, dst);

    // 正常推入 1 件。
    let stage = dropper_push_stage(&containers, src_pos, dst_pos, 2, Port::Store, false).unwrap();
    crate::commit(&mut containers, stage, 100);
    assert_eq!(
        containers.get(src_pos).unwrap().slots()[2].unwrap().count,
        2
    );
    assert_eq!(
        containers.get(dst_pos).unwrap().slots()[0].unwrap().count,
        1
    );

    // 目标上锁且不授权时拒绝推入，不扣源格。
    let mut locked = Access::placed(7);
    assert!(locked.install(7, true));
    containers.locks.set(dst_pos, Some(Arc::new(locked)));
    assert!(dropper_push_stage(&containers, src_pos, dst_pos, 2, Port::Store, false).is_none());
    assert_eq!(
        containers.get(src_pos).unwrap().slots()[2].unwrap().count,
        2
    );

    // 解锁后目标已满时同样不扣源格。
    containers.locks.set(dst_pos, None);
    containers.set_slots(dst_pos, vec![Some(ItemStack::new(stone, 64))]);
    assert!(dropper_push_stage(&containers, src_pos, dst_pos, 2, Port::Store, false).is_none());
    assert_eq!(
        containers.get(src_pos).unwrap().slots()[2].unwrap().count,
        2
    );
}

#[test]
fn replace_one_stage_swaps_in_place_or_spills_when_full() {
    let reg = items();
    let water = reg.id("bucket_water").unwrap();
    let empty = reg.id("bucket").unwrap();
    let stone = reg.id("stone").unwrap();
    let mut containers = Containers::new(reg.clone());
    let pos = [0_i64, 10, 0];

    // 单个水桶原地换成空桶。
    let mut c = Chest::new(EMITTER_SLOTS, reg.clone());
    c.slots[0] = Some(ItemStack::new(water, 1));
    containers.insert(pos, c);
    let (stage, spill) = replace_one_stage(&containers, pos, 0, "bucket").unwrap();
    assert!(spill.is_none());
    crate::commit(&mut containers, stage, 100);
    assert_eq!(containers.get(pos).unwrap().slots()[0].unwrap().item, empty);

    // 满仓且堆叠 > 1 时，回填物品走溢出而不丢件。
    let mut full = Chest::new(EMITTER_SLOTS, reg.clone());
    for slot in &mut full.slots {
        *slot = Some(ItemStack::new(stone, 64));
    }
    full.slots[0] = Some(ItemStack::new(water, 2));
    containers.insert(pos, full);
    let (stage, spill) = replace_one_stage(&containers, pos, 0, "bucket").unwrap();
    assert_eq!(spill.unwrap().item, "bucket");
    crate::commit(&mut containers, stage, 200);
    assert_eq!(containers.get(pos).unwrap().slots()[0].unwrap().count, 1);
}

#[test]
fn replace_one_res_stage_preserves_payload_metadata() {
    let reg = items();
    let empty = reg.id("bucket").unwrap();
    let mut containers = Containers::new(reg.clone());
    let pos = [1_i64, 10, 0];
    let mut c = Chest::new(EMITTER_SLOTS, reg.clone());
    c.slots[0] = Some(ItemStack::new(empty, 1));
    containers.insert(pos, c);

    let tagged = ResKey::new(
        "bucket_water".to_owned(),
        vec![("payload.base:test".to_owned(), vec![1, 2, 3])],
    );
    let (stage, spill) = replace_one_res_stage(&containers, pos, 0, &tagged).unwrap();
    assert!(spill.is_none());
    crate::commit(&mut containers, stage, 300);
    let out = containers.get(pos).unwrap().slots()[0].unwrap();
    assert_eq!(containers.get(pos).unwrap().key_of(&out), tagged);
}
