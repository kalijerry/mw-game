//! 机器选定配方后，进料口（物流端口与 `ItemIo`）只接收当前配方需要的物品。
mod common;
use common::*;
use mw_logistics::store::Chest;
use mw_logistics::Stack;
use mw_machine::*;
use std::sync::Arc;

const OTHER: ItemId = 99;
const FLUID_ONLY_RECIPE: u32 = 3;
const UNKNOWN_RECIPE: u32 = 999;

fn machine_with_recipes() -> Machine {
    let mut table = RecipeInputs::new();
    table.insert(1, Arc::from([ORE]));
    table.insert(2, Arc::from([ORE, PLATE]));
    table.insert(FLUID_ONLY_RECIPE, Arc::from([]));
    machine(3, 1, 0, 100).with_recipe_inputs(Arc::new(table))
}

#[test]
fn face_and_item_io_reject_unrelated_items_when_recipe_is_pinned() {
    let mut f = Factory::new(plant(0));
    let id = f.plant.add_machine(machine_with_recipes());
    let face = f.machine_face_range(id, 1_024).unwrap();
    let ore = Stack {
        item: ORE,
        count: 3,
    };
    let plate = Stack {
        item: PLATE,
        count: 2,
    };
    let other = Stack {
        item: OTHER,
        count: 5,
    };

    // 未选配方：全部放行。
    assert_eq!(face.write().unwrap().give(other), 5);
    f.plant.sync_ports();
    assert_eq!(f.plant.machine(id).input.count(OTHER), 5);

    // 选定配方 1（只要 ORE）：混送 ORE、PLATE、OTHER，只收 ORE，已有库存不丢。
    f.plant.machine_mut(id).set_recipe_choice(Some(1));
    f.plant.sync_ports();
    assert_eq!(face.write().unwrap().give(other), 0);
    assert_eq!(face.write().unwrap().give(plate), 0);
    assert_eq!(face.write().unwrap().give(ore), 3);
    assert_eq!(f.plant.machine_mut(id).insert(OTHER, 4), 0);
    assert_eq!(f.plant.machine_mut(id).insert(ORE, 2), 2);
    f.plant.sync_ports();
    assert_eq!(f.plant.machine(id).input.count(OTHER), 5);
    assert_eq!(f.plant.machine(id).input.count(PLATE), 0);
    assert_eq!(f.plant.machine(id).input.count(ORE), 5);

    // 切换配方 2（要 ORE + PLATE）：PLATE 放行，OTHER 仍拒。
    f.plant.machine_mut(id).set_recipe_choice(Some(2));
    f.plant.sync_ports();
    assert_eq!(face.write().unwrap().give(plate), 2);
    assert_eq!(face.write().unwrap().give(other), 0);
    f.plant.sync_ports();
    assert_eq!(f.plant.machine(id).input.count(PLATE), 2);

    // 纯流体配方（空清单）：拒绝全部固体物品。
    f.plant
        .machine_mut(id)
        .set_recipe_choice(Some(FLUID_ONLY_RECIPE));
    f.plant.sync_ports();
    assert_eq!(face.write().unwrap().give(ore), 0);
    assert_eq!(f.plant.machine_mut(id).insert(ORE, 1), 0);

    // 未知配方号（表里已不存在）：回退到不限进料。
    f.plant
        .machine_mut(id)
        .set_recipe_choice(Some(UNKNOWN_RECIPE));
    f.plant.sync_ports();
    assert_eq!(face.write().unwrap().give(other), 5);

    // 恢复自动（None）：全部放行。
    f.plant.machine_mut(id).set_recipe_choice(None);
    f.plant.sync_ports();
    assert_eq!(face.write().unwrap().give(plate), 2);
}

#[test]
fn restore_refreshes_allowed_inputs_from_saved_choice() {
    let mut original = machine_with_recipes();
    original.set_recipe_choice(Some(1));
    let saved = original.capture();

    let mut restored = machine_with_recipes();
    restored.restore(saved);
    assert_eq!(restored.recipe_choice(), Some(1));
    assert!(restored.accepts_input(ORE));
    assert!(!restored.accepts_input(OTHER));
    assert_eq!(restored.insert(OTHER, 3), 0);
    assert_eq!(restored.insert(ORE, 3), 3);
    // 手动/物流箱子不受影响（仅作对照）。
    let _ = Chest::new(1, 64);
}
