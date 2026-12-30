//! 批改命令确定性规划器（`mw_cheats::bulk_cmd`）集成测试。

use mw_cheats::bulk_cmd::{
    check_volume, plan_clone, plan_fill, plan_setblock, BlockBox, BlockPos, BulkCmdError,
    CloneMode, FillCellAction, FillMode, SetblockAction, SetblockMode, DEFAULT_BULK_LIMIT,
};
use mw_coord::Coord;
use std::collections::BTreeMap;

fn apply_clone(
    world: &mut BTreeMap<BlockPos, &'static str>,
    plan: &mw_cheats::bulk_cmd::ClonePlan,
) {
    for step in &plan.steps {
        let src_val = world.get(&step.src).copied();
        match src_val {
            Some(block) => {
                world.insert(step.dst, block);
            }
            None if !step.skip_air => {
                world.remove(&step.dst);
            }
            None => {}
        }
    }
}

#[test]
fn box_normalization_and_64_bit_volume_are_overflow_safe() {
    let base: Coord = 5_000_000_000;
    let b = BlockBox::from_corners([base + 2, 10, -base], [base, 12, -base - 1]);
    assert_eq!(b.min, [base, 10, -base - 1]);
    assert_eq!(b.max, [base + 2, 12, -base]);
    assert_eq!(b.size(), [3, 3, 2]);
    assert_eq!(b.volume(), Some(18));
    assert_eq!(check_volume(&b, DEFAULT_BULK_LIMIT), Ok(18));

    let extreme = BlockBox::from_corners([Coord::MIN, 0, 0], [Coord::MAX, 0, 0]);
    assert_eq!(extreme.volume(), Some((1_u128) << 64));
    assert_eq!(
        check_volume(&extreme, DEFAULT_BULK_LIMIT),
        Err(BulkCmdError::VolumeExceeded {
            requested: (1_u128) << 64,
            limit: DEFAULT_BULK_LIMIT,
        })
    );

    let overflow_3d = BlockBox::from_corners(
        [Coord::MIN, Coord::MIN, Coord::MIN],
        [Coord::MAX, Coord::MAX, Coord::MAX],
    );
    assert_eq!(overflow_3d.volume(), None);
    assert_eq!(
        check_volume(&overflow_3d, DEFAULT_BULK_LIMIT),
        Err(BulkCmdError::VolumeOverflow)
    );
}

#[test]
fn setblock_modes_and_validation() {
    assert_eq!(
        SetblockMode::parse_word("REPLACE"),
        Ok(SetblockMode::Replace)
    );
    assert_eq!(SetblockMode::parse_word("keep"), Ok(SetblockMode::Keep));
    assert_eq!(
        SetblockMode::parse_word("Destroy"),
        Ok(SetblockMode::Destroy)
    );
    assert!(SetblockMode::parse_word("invalid").is_err());

    let p = [5_000_000_001, 64, -5_000_000_002];
    assert_eq!(
        plan_setblock(p, "   ", SetblockMode::Replace),
        Err(BulkCmdError::EmptyBlockId)
    );
    let r = plan_setblock(p, " stone ", SetblockMode::Replace).unwrap();
    assert_eq!(r.block, "stone");
    assert_eq!(r.action, SetblockAction::Place);
    assert_eq!(
        plan_setblock(p, "stone", SetblockMode::Keep)
            .unwrap()
            .action,
        SetblockAction::PlaceIfAir
    );
    assert_eq!(
        plan_setblock(p, "stone", SetblockMode::Destroy)
            .unwrap()
            .action,
        SetblockAction::BreakAndPlace
    );
}

#[test]
fn fill_modes_produce_deterministic_plans_and_enforce_limit() {
    let a = [0, 0, 0];
    let b = [2, 2, 2];

    let rep = plan_fill(a, b, "stone", FillMode::Replace, DEFAULT_BULK_LIMIT).unwrap();
    assert_eq!(rep.volume, 27);
    assert_eq!(rep.cells.len(), 27);
    assert!(rep.cells.iter().all(|c| c.action == FillCellAction::Place));

    let keep = plan_fill(a, b, "stone", FillMode::Keep, DEFAULT_BULK_LIMIT).unwrap();
    assert!(keep
        .cells
        .iter()
        .all(|c| c.action == FillCellAction::PlaceIfAir));

    let dest = plan_fill(a, b, "stone", FillMode::Destroy, DEFAULT_BULK_LIMIT).unwrap();
    assert!(dest
        .cells
        .iter()
        .all(|c| c.action == FillCellAction::BreakAndPlace));

    let hollow = plan_fill(a, b, "glass", FillMode::Hollow, DEFAULT_BULK_LIMIT).unwrap();
    assert_eq!(hollow.cells.len(), 27);
    let cleared: Vec<_> = hollow
        .cells
        .iter()
        .filter(|c| c.action == FillCellAction::ClearInterior)
        .map(|c| c.pos)
        .collect();
    assert_eq!(cleared, vec![[1, 1, 1]]);

    let outline = plan_fill(a, b, "brick", FillMode::Outline, DEFAULT_BULK_LIMIT).unwrap();
    assert_eq!(outline.volume, 27);
    assert_eq!(outline.cells.len(), 26);
    assert!(outline.cells.iter().all(|c| c.pos != [1, 1, 1]));

    let over = plan_fill([0, 0, 0], [31, 31, 32], "stone", FillMode::Replace, 32_768);
    assert_eq!(
        over,
        Err(BulkCmdError::VolumeExceeded {
            requested: 33_792,
            limit: 32_768,
        })
    );

    let repeat = plan_fill(b, a, "glass", FillMode::Hollow, DEFAULT_BULK_LIMIT).unwrap();
    assert_eq!(hollow, repeat);
}

#[test]
fn clone_rejects_overlap_without_force_and_preserves_data_with_reverse_order() {
    let mut world = BTreeMap::new();
    world.insert([0, 0, 0], "a");
    world.insert([1, 0, 0], "b");
    world.insert([2, 0, 0], "c");

    assert_eq!(
        plan_clone([0, 0, 0], [2, 0, 0], [1, 0, 0], CloneMode::Replace, 64),
        Err(BulkCmdError::OverlapForbidden)
    );
    assert_eq!(
        plan_clone([0, 0, 0], [2, 0, 0], [1, 0, 0], CloneMode::Masked, 64),
        Err(BulkCmdError::OverlapForbidden)
    );

    let shift_pos = plan_clone([0, 0, 0], [2, 0, 0], [1, 0, 0], CloneMode::Force, 64).unwrap();
    assert!(shift_pos.overlapped);
    assert_eq!(shift_pos.reverse_axes, [true, false, false]);
    apply_clone(&mut world, &shift_pos);
    assert_eq!(world.get(&[1, 0, 0]), Some(&"a"));
    assert_eq!(world.get(&[2, 0, 0]), Some(&"b"));
    assert_eq!(world.get(&[3, 0, 0]), Some(&"c"));

    let mut world_neg = BTreeMap::new();
    world_neg.insert([1, 0, 0], "x");
    world_neg.insert([2, 0, 0], "y");
    world_neg.insert([3, 0, 0], "z");
    let shift_neg = plan_clone([1, 0, 0], [3, 0, 0], [0, 0, 0], CloneMode::Force, 64).unwrap();
    assert!(shift_neg.overlapped);
    assert_eq!(shift_neg.reverse_axes, [false, false, false]);
    apply_clone(&mut world_neg, &shift_neg);
    assert_eq!(world_neg.get(&[0, 0, 0]), Some(&"x"));
    assert_eq!(world_neg.get(&[1, 0, 0]), Some(&"y"));
    assert_eq!(world_neg.get(&[2, 0, 0]), Some(&"z"));

    assert_eq!(
        plan_clone(
            [0, 0, 0],
            [2, 0, 0],
            [Coord::MAX - 1, 0, 0],
            CloneMode::Replace,
            64
        ),
        Err(BulkCmdError::DestOutOfBounds)
    );
}

#[test]
fn clone_masked_skips_air_and_replace_overwrites_with_air() {
    let mut world = BTreeMap::new();
    world.insert([0, 0, 0], "solid");
    world.insert([10, 0, 0], "keep_me");
    world.insert([11, 0, 0], "keep_me_too");

    let masked = plan_clone([0, 0, 0], [1, 0, 0], [10, 0, 0], CloneMode::Masked, 64).unwrap();
    assert!(!masked.overlapped);
    apply_clone(&mut world, &masked);
    assert_eq!(world.get(&[10, 0, 0]), Some(&"solid"));
    assert_eq!(world.get(&[11, 0, 0]), Some(&"keep_me_too"));

    let replace = plan_clone([0, 0, 0], [1, 0, 0], [10, 0, 0], CloneMode::Replace, 64).unwrap();
    apply_clone(&mut world, &replace);
    assert_eq!(world.get(&[10, 0, 0]), Some(&"solid"));
    assert_eq!(world.get(&[11, 0, 0]), None);
}
