//! 穿戴护甲后，生命值快照带上护甲、韧性和击退抗性；脱下后归零。
use crate::world;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;

/// 在背包窗口里对一格做快速移动。
fn quick(b: &mut Stepper, region: Region, slot: u16) {
    let op = SlotOp {
        region,
        kind: KIND_QUICK,
        slot,
        slot2: 0,
        button: 0,
        count: 1,
    };
    b.slots(Window::Inventory, &[op]).unwrap();
}

/// 要一件护甲并穿上。
fn wear(b: &mut Stepper, key: &str) {
    b.hold(key, 1).unwrap();
    let slot = b.inv.selected as u16;
    quick(b, Region::Player, slot);
    b.until("穿上护甲", |b| b.count(key) == 0).unwrap();
}

/// 快照里的护甲、韧性、击退抗性。
fn armor(b: &Stepper) -> (u32, u32, u16) {
    let view = b.game.vitals_view();
    (
        view.armor,
        view.armor_toughness,
        view.knockback_resistance_permille,
    )
}

#[test]
fn a_full_heavy_iron_set_shows_in_the_vitals_view() {
    let mut w = world(2026);
    let b = &mut w.bench;
    for part in ["helmet", "chestplate", "leggings", "boots"] {
        wear(b, &format!("heavy_iron_{part}"));
    }
    b.beats(2).unwrap();
    assert_eq!(armor(b), (20, 8, 600));
}

#[test]
fn taking_the_helmet_off_clears_the_vitals_view() {
    let mut w = world(2026);
    let b = &mut w.bench;
    wear(b, "fiber_helmet");
    b.beats(2).unwrap();
    assert_eq!(b.game.vitals_view().armor, 1);
    quick(b, Region::Armor, 0);
    b.until("脱下头盔", |b| b.count("fiber_helmet") == 1)
        .unwrap();
    b.beats(2).unwrap();
    assert_eq!(b.game.vitals_view().armor, 0);
}
