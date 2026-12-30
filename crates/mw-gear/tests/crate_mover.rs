//! 箱机搬运车纯底座状态机验收测试。

use std::collections::BTreeMap;

use mw_coord::Coord;
use mw_gear::crate_mover::{
    ContainerKind, CrateMover, Facing, MovedContainer, MoverError, MoverLimits, SlotEntry,
    TargetCell,
};

fn sample_machine() -> MovedContainer {
    let mut extra = BTreeMap::new();
    extra.insert("mode".to_string(), "auto".to_string());
    extra.insert("progress_ms".to_string(), "1250".to_string());
    MovedContainer {
        kind: ContainerKind::SingleMachine,
        block_id: "base:smelter_basic".to_string(),
        facing: Facing::East,
        recipe_id: Some("base:smelt_iron_ingot".to_string()),
        slots: vec![
            SlotEntry {
                slot: 0,
                item_id: "base:ore_iron".to_string(),
                count: 16,
                contains_loaded_mover: false,
            },
            SlotEntry {
                slot: 1,
                item_id: "base:ingot_iron".to_string(),
                count: 4,
                contains_loaded_mover: false,
            },
        ],
        extra,
    }
}

fn empty_cell(pos: [Coord; 3]) -> TargetCell {
    TargetCell {
        pos,
        is_empty: true,
        reachable: true,
    }
}

#[test]
fn round_trip_preserves_slots_facing_recipe_and_extra() {
    let origin: Coord = 10_000_000_000;
    let actor = [origin, 0, origin];
    let src = [origin + 2, 0, origin];
    let dst = [origin, 0, origin + 3];
    let limits = MoverLimits {
        durability_per_op: 2,
        energy_per_op: 10,
        ..MoverLimits::default()
    };
    let mut mover = CrateMover::new(10, 50, limits);
    let original = sample_machine();

    mover.pickup(actor, src, true, original.clone()).unwrap();
    assert!(mover.is_loaded());
    assert_eq!(mover.durability(), 8);
    assert_eq!(mover.energy(), 40);
    assert_eq!(mover.cargo(), Some(&original));

    let placed = mover.place(actor, empty_cell(dst), None).unwrap();
    assert!(!mover.is_loaded());
    assert_eq!(mover.durability(), 6);
    assert_eq!(mover.energy(), 30);
    assert_eq!(placed, original);
}

#[test]
fn place_can_override_facing_without_losing_contents() {
    let actor = [0, 0, 0];
    let mut mover = CrateMover::with_defaults(4, 0);
    let original = sample_machine();

    mover
        .pickup(actor, [1, 0, 0], true, original.clone())
        .unwrap();
    let placed = mover
        .place(actor, empty_cell([0, 0, 1]), Some(Facing::South))
        .unwrap();
    assert_eq!(placed.facing, Facing::South);
    assert_eq!(placed.slots, original.slots);
    assert_eq!(placed.recipe_id, original.recipe_id);
    assert_eq!(placed.extra, original.extra);
}

#[test]
fn rejects_double_pickup_and_empty_place_without_mutation() {
    let actor = [0, 0, 0];
    let mut mover = CrateMover::with_defaults(5, 0);

    assert_eq!(
        mover.place(actor, empty_cell([1, 0, 0]), None),
        Err(MoverError::Empty)
    );
    assert_eq!(mover.durability(), 5);

    let first = sample_machine();
    mover.pickup(actor, [1, 0, 0], true, first.clone()).unwrap();
    assert_eq!(
        mover.pickup(actor, [1, 0, 0], true, sample_machine()),
        Err(MoverError::AlreadyLoaded)
    );
    assert_eq!(mover.durability(), 4);
    assert_eq!(mover.cargo(), Some(&first));
}

#[test]
fn rejects_nested_loaded_mover() {
    let actor = [0, 0, 0];
    let mut mover = CrateMover::with_defaults(5, 0);
    let mut crate_box = sample_machine();
    crate_box.kind = ContainerKind::StorageCrate;
    crate_box.recipe_id = None;
    crate_box.slots.push(SlotEntry {
        slot: 2,
        item_id: "base:crate_mover".to_string(),
        count: 1,
        contains_loaded_mover: true,
    });

    assert!(crate_box.has_loaded_mover());
    assert_eq!(
        mover.pickup(actor, [1, 0, 0], true, crate_box),
        Err(MoverError::NestedLoadedMover)
    );
    assert!(!mover.is_loaded());
    assert_eq!(mover.durability(), 5);
}

#[test]
fn checks_target_occupied_unreachable_and_large_coord_range() {
    let origin: Coord = 50_000_000_000;
    let actor = [origin, 0, origin];
    let mut mover = CrateMover::with_defaults(10, 0);

    assert_eq!(
        mover.pickup(actor, [origin + 7, 0, origin], true, sample_machine()),
        Err(MoverError::TargetUnreachable)
    );
    assert_eq!(
        mover.pickup(actor, [origin + 1, 0, origin], false, sample_machine()),
        Err(MoverError::TargetUnreachable)
    );

    mover
        .pickup(actor, [origin + 1, 0, origin], true, sample_machine())
        .unwrap();

    let occupied = TargetCell {
        pos: [origin, 0, origin + 1],
        is_empty: false,
        reachable: true,
    };
    assert_eq!(
        mover.place(actor, occupied, None),
        Err(MoverError::TargetOccupied)
    );

    let blocked = TargetCell {
        pos: [origin, 0, origin + 1],
        is_empty: true,
        reachable: false,
    };
    assert_eq!(
        mover.place(actor, blocked, None),
        Err(MoverError::TargetUnreachable)
    );
    assert_eq!(
        mover.place(actor, empty_cell([origin + 6, 0, origin + 1]), None),
        Err(MoverError::TargetUnreachable)
    );
    assert!(mover.is_loaded());
    assert_eq!(mover.durability(), 9);
}

#[test]
fn enforces_durability_and_energy_with_capped_restore() {
    let actor = [0, 0, 0];
    let limits = MoverLimits {
        durability_per_op: 2,
        energy_per_op: 5,
        ..MoverLimits::default()
    };
    let mut mover = CrateMover::new(3, 8, limits);

    mover
        .pickup(actor, [1, 0, 0], true, sample_machine())
        .unwrap();
    assert_eq!(
        mover.place(actor, empty_cell([0, 0, 1]), None),
        Err(MoverError::InsufficientDurability { have: 1, need: 2 })
    );
    mover.repair(10);
    assert_eq!(mover.durability(), 3);
    assert_eq!(
        mover.place(actor, empty_cell([0, 0, 1]), None),
        Err(MoverError::InsufficientEnergy { have: 3, need: 5 })
    );
    mover.recharge(20);
    assert_eq!(mover.energy(), 8);
    assert!(mover.place(actor, empty_cell([0, 0, 1]), None).is_ok());
}

#[test]
fn validates_slot_limits_duplicates_and_item_overflow() {
    let limits = MoverLimits {
        max_slots: 2,
        max_total_items: 100,
        ..MoverLimits::default()
    };

    let mut too_many_slots = sample_machine();
    too_many_slots.slots.push(SlotEntry {
        slot: 2,
        item_id: "base:coal".to_string(),
        count: 1,
        contains_loaded_mover: false,
    });
    assert_eq!(
        too_many_slots.validate(limits),
        Err(MoverError::TooManySlots { count: 3, max: 2 })
    );

    let mut duplicate = sample_machine();
    duplicate.slots[1].slot = 0;
    assert_eq!(
        duplicate.validate(limits),
        Err(MoverError::DuplicateSlot { slot: 0 })
    );

    let mut overflow = sample_machine();
    overflow.slots[0].count = u64::MAX;
    overflow.slots[1].count = 1;
    assert_eq!(overflow.total_items(), None);
    assert_eq!(
        overflow.validate(limits),
        Err(MoverError::ItemCountOverflow)
    );

    let mut too_many_items = sample_machine();
    too_many_items.slots[0].count = 90;
    too_many_items.slots[1].count = 11;
    assert_eq!(
        too_many_items.validate(limits),
        Err(MoverError::TooManyItems {
            total: 101,
            max: 100
        })
    );
}

#[test]
fn serde_json_round_trip_is_deterministic() {
    let mut mover = CrateMover::with_defaults(8, 20);
    mover
        .pickup([0, 0, 0], [1, 0, 0], true, sample_machine())
        .unwrap();

    let json = serde_json::to_string(&mover).unwrap();
    let decoded: CrateMover = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, mover);
    assert_eq!(serde_json::to_string(&decoded).unwrap(), json);
}
