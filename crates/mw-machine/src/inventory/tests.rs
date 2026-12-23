use super::*;

#[test]
fn promotion_preserves_reservations_capacity_and_save_order() {
    let mut inv = Inventory::new(10);
    assert_eq!(inv.space(7), 10);
    assert!(inv.raw_slots().is_empty());
    inv.set_capacity(7, 8);
    inv.reserve(7, 3);
    assert_eq!(inv.insert(7, 10), 5);
    assert_eq!(inv.raw_slots(), [(7, 5, 3, 8)]);
    assert_eq!(inv.count(1), 0);
    assert!(matches!(inv.slots, Slots::One(7, _)));

    assert_eq!(inv.insert(1, 11), 10);
    assert_eq!(inv.raw_slots(), [(1, 10, 0, 10), (7, 5, 3, 8)]);
    assert_eq!(inv.space(7), 0);
    inv.commit(7, 3);
    assert_eq!(inv.items(), [(1, 10), (7, 8)]);
    assert_eq!(inv.extract(7, 10), 8);
    assert_eq!(inv.items(), [(1, 10)]);
    assert_eq!(inv.raw_slots(), [(1, 10, 0, 10), (7, 0, 0, 8)]);

    let mut restored = Inventory::new(10);
    for (item, count, reserved, cap) in inv.raw_slots() {
        restored.restore_slot(item, count, reserved, cap);
    }
    assert_eq!(restored, inv);
}

#[test]
fn blank_slots_are_neither_saved_nor_rebuilt() {
    let mut inv = Inventory::new(10);
    inv.reserve(500, 3);
    assert_eq!(inv.take_first(1024, 1), None);
    assert_eq!(inv.extract(7, 1), 0);
    assert_eq!(inv.raw_slots(), [(500, 0, 3, 10)]);
    let mut restored = Inventory::new(10);
    restored.restore_slot(2, 0, 0, 10);
    assert!(matches!(restored.slots, Slots::Empty));
    for (id, count, reserved, cap) in inv.raw_slots() {
        restored.restore_slot(id, count, reserved, cap);
    }
    assert_eq!(restored, inv);
    restored.commit(500, 3);
    assert_eq!(restored.take_first(500, 1), None);
    assert_eq!(restored.take_first(501, 1), Some((500, 1)));
    assert_eq!(restored.raw_slots(), [(500, 2, 0, 10)]);
}

#[test]
fn restore_clamps_replaces_and_preserves_zero_slots() {
    let mut inv = Inventory::default();
    inv.restore_slot(0, 5, 2, 4);
    assert_eq!(inv.raw_slots(), [(0, 2, 2, 4)]);
    inv.restore_slot(0, 5, 7, 3);
    assert_eq!(inv.raw_slots(), [(0, 0, 3, 3)]);
    assert_eq!(inv.extract(9, 1), 0);
    assert_eq!(inv.raw_slots(), [(0, 0, 3, 3)]);
    inv.restore_slot(9, 3, 4, 6);
    assert_eq!(inv.raw_slots(), [(0, 0, 3, 3), (9, 2, 4, 6)]);
    assert_eq!(inv.space(1), 0);
}
