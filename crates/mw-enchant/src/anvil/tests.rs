//! `mw_enchant::anvil` 单元测试。

use super::*;

#[test]
fn prior_work_penalty_grows_and_saturates() {
    assert_eq!(prior_work_penalty(0), 0);
    assert_eq!(prior_work_penalty(1), 1);
    assert_eq!(prior_work_penalty(2), 3);
    assert_eq!(prior_work_penalty(3), 7);
    assert_eq!(prior_work_penalty(4), 15);
    assert_eq!(prior_work_penalty(62), (1u64 << 62) - 1);
    assert_eq!(prior_work_penalty(63), u64::MAX / 2);
    assert_eq!(prior_work_penalty(64), u64::MAX);
    assert_eq!(prior_work_penalty(u32::MAX), u64::MAX);
}

#[test]
fn combine_repair_adds_bonus_and_caps_at_max() {
    // 200 max -> 12% bonus = 24. 50 + 60 + 24 = 134.
    let plan = combine_repair(200, 50, 60, 0, 0).unwrap();
    assert_eq!(plan.new_durability, 134);
    assert_eq!(plan.restored, 84);
    assert_eq!(plan.xp_cost, COMBINE_BASE_XP);
    assert_eq!(plan.new_prior_work, 1);
    assert_eq!(plan.penalty_delta, 1);

    // Caps at max_durability.
    let capped = combine_repair(100, 60, 50, 2, 1).unwrap();
    assert_eq!(capped.new_durability, 100);
    assert_eq!(capped.restored, 40);
    assert_eq!(capped.xp_cost, COMBINE_BASE_XP + 3 + 1);
    assert_eq!(capped.new_prior_work, 3);
    assert_eq!(capped.penalty_delta, 4);
}

#[test]
fn combine_repair_handles_high_prior_work_without_overflow() {
    let plan = combine_repair(u32::MAX, 100, 50, u32::MAX, u32::MAX).unwrap();
    assert_eq!(plan.xp_cost, u64::MAX);
    assert_eq!(plan.new_prior_work, u32::MAX);
    assert_eq!(plan.penalty_delta, 0);
}

#[test]
fn combine_repair_rejects_invalid_inputs() {
    assert_eq!(
        combine_repair(3, 1, 0, 0, 0),
        Err(AnvilError::NothingToRepair)
    );
    assert_eq!(
        combine_repair(0, 0, 0, 0, 0),
        Err(AnvilError::ZeroMaxDurability)
    );
    assert_eq!(
        combine_repair(100, 101, 10, 0, 0),
        Err(AnvilError::DurabilityOverflow {
            current: 101,
            max: 100
        })
    );
    assert_eq!(
        combine_repair(100, 10, 101, 0, 0),
        Err(AnvilError::DurabilityOverflow {
            current: 101,
            max: 100
        })
    );
    assert_eq!(
        combine_repair(100, 100, 50, 0, 0),
        Err(AnvilError::NothingToRepair)
    );
}

#[test]
fn material_repair_restores_25_percent_per_unit() {
    // 100 max -> 25 per unit.
    let one = material_repair(100, 20, 1, 0).unwrap();
    assert_eq!(one.new_durability, 45);
    assert_eq!(one.restored, 25);
    assert_eq!(one.xp_cost, 1);
    assert_eq!(one.new_prior_work, 1);
    assert_eq!(one.penalty_delta, 1);

    // Providing 10 materials only charges the 2 needed to go from 60 -> 100.
    let over = material_repair(100, 60, 10, 2).unwrap();
    assert_eq!(over.new_durability, 100);
    assert_eq!(over.restored, 40);
    assert_eq!(over.xp_cost, 2 + 3);
    assert_eq!(over.new_prior_work, 3);
    assert_eq!(over.penalty_delta, 4);

    // Tiny item (max_durability = 3) still repairs at least 1 per material.
    let tiny = material_repair(3, 1, 1, 0).unwrap();
    assert_eq!(tiny.new_durability, 2);
    assert_eq!(tiny.restored, 1);
}

#[test]
fn material_repair_rejects_invalid_inputs() {
    assert_eq!(
        material_repair(0, 0, 1, 0),
        Err(AnvilError::ZeroMaxDurability)
    );
    assert_eq!(
        material_repair(50, 60, 1, 0),
        Err(AnvilError::DurabilityOverflow {
            current: 60,
            max: 50
        })
    );
    assert_eq!(
        material_repair(50, 50, 1, 0),
        Err(AnvilError::NothingToRepair)
    );
    assert_eq!(
        material_repair(50, 10, 0, 0),
        Err(AnvilError::NothingToRepair)
    );
}

#[test]
fn validate_custom_name_trims_and_enforces_rules() {
    assert_eq!(validate_custom_name("  星铁镐  ").unwrap(), "星铁镐");
    assert_eq!(
        validate_custom_name("  ").unwrap_err(),
        AnvilError::EmptyName
    );
    assert_eq!(
        validate_custom_name("\n\t").unwrap_err(),
        AnvilError::EmptyName
    );
    assert_eq!(
        validate_custom_name("bad\nname").unwrap_err(),
        AnvilError::ControlCharInName
    );
    assert_eq!(
        validate_custom_name("bad\0name").unwrap_err(),
        AnvilError::ControlCharInName
    );
    assert_eq!(
        validate_custom_name("bad\x7fname").unwrap_err(),
        AnvilError::ControlCharInName
    );

    let exact_32: String = "刃".repeat(MAX_CUSTOM_NAME_CHARS);
    assert_eq!(validate_custom_name(&exact_32).unwrap(), exact_32);

    let over_33: String = "a".repeat(MAX_CUSTOM_NAME_CHARS + 1);
    assert_eq!(
        validate_custom_name(&over_33).unwrap_err(),
        AnvilError::NameTooLong {
            len: 33,
            max: MAX_CUSTOM_NAME_CHARS
        }
    );
}
