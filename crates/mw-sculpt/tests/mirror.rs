//! 水平镜像雕刻规则测试：对称映射、溢出边界、重叠去重、状态方块保护与单步撤销/重做。

use mw_sculpt::{
    mirror_pos, mirror_region, Mask, MirrorAxis, Pattern, Region, SculptError, SculptSession,
    SculptWorld,
};
use mw_world::{BlockId, BlockPos, Coord, AIR};
use std::collections::BTreeMap;

#[derive(Default)]
struct MockWorld {
    cells: BTreeMap<BlockPos, BlockId>,
    stateful: Vec<BlockId>,
}

impl SculptWorld for MockWorld {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.cells.get(&pos).copied().unwrap_or(AIR))
    }

    fn is_stateful(&self, id: BlockId) -> bool {
        self.stateful.contains(&id)
    }

    fn is_solid(&self, id: BlockId) -> bool {
        id != AIR
    }

    fn is_liquid(&self, _id: BlockId) -> bool {
        false
    }

    fn apply_batch(&mut self, edits: &[(BlockPos, BlockId)]) -> usize {
        let mut changed = 0;
        for &(p, id) in edits {
            let old = self.cells.insert(p, id).unwrap_or(AIR);
            if old != id {
                changed += 1;
            }
        }
        changed
    }
}

#[test]
fn mirror_pos_and_region_handle_large_coords_and_reject_overflow() {
    let p = BlockPos::new(10, 4, -3);
    assert_eq!(
        mirror_pos(p, MirrorAxis::X(0)).unwrap(),
        BlockPos::new(-10, 4, -3)
    );
    assert_eq!(
        mirror_pos(p, MirrorAxis::Z(2)).unwrap(),
        BlockPos::new(10, 4, 7)
    );
    let r = Region::from_corners(BlockPos::new(2, 1, 0), BlockPos::new(5, 3, 2));
    assert_eq!(
        mirror_region(r, MirrorAxis::X(0)).unwrap(),
        Region::from_corners(BlockPos::new(-5, 1, 0), BlockPos::new(-2, 3, 2))
    );
    let huge = BlockPos::new(Coord::MIN, 0, 0);
    assert_eq!(
        mirror_pos(huge, MirrorAxis::X(Coord::MAX)),
        Err(SculptError::OutOfBounds)
    );
    assert_eq!(
        mirror_pos(BlockPos::new(0, 0, 0), MirrorAxis::X(Coord::MAX)),
        Err(SculptError::OutOfBounds)
    );
}

#[test]
fn mirrored_set_and_replace_dedup_protect_stateful_and_undo_in_one_step() {
    let stone = BlockId(1);
    let brick = BlockId(2);
    let chest = BlockId(3);
    let mut world = MockWorld {
        cells: BTreeMap::new(),
        stateful: vec![chest],
    };
    // 选区跨过对称轴 x=1，确保重叠格去重且只记一步撤销。
    let mut session = SculptSession::new();
    session.set_pos1(BlockPos::new(0, 0, 0));
    session.set_pos2(BlockPos::new(2, 0, 1));
    world.cells.insert(BlockPos::new(2, 0, 0), chest);
    let sum = session
        .exec_set_mirrored(&mut world, MirrorAxis::X(1), &Pattern::single(stone))
        .unwrap();
    // x=0..=2 与镜像 x=0..=2 重叠，总候选去重后为 6 格，其中 1 格为状态方块跳过。
    assert_eq!(sum.total, 6);
    assert_eq!(sum.skipped_stateful, 1);
    assert_eq!(sum.changed, 5);
    assert_eq!(world.block(BlockPos::new(2, 0, 0)), Some(chest));
    assert_eq!(world.block(BlockPos::new(0, 0, 0)), Some(stone));

    let undone = session.exec_undo(&mut world, 1).unwrap();
    assert_eq!(undone.changed, 5);
    assert_eq!(world.block(BlockPos::new(0, 0, 0)), Some(AIR));
    assert_eq!(world.block(BlockPos::new(2, 0, 0)), Some(chest));

    // 不重叠选区联合替换并验证单步撤销恢复两侧。
    session.set_pos1(BlockPos::new(3, 0, 0));
    session.set_pos2(BlockPos::new(4, 0, 0));
    world.cells.insert(BlockPos::new(3, 0, 0), stone);
    world.cells.insert(BlockPos::new(-3, 0, 0), stone);
    let rsum = session
        .exec_replace_mirrored(
            &mut world,
            MirrorAxis::X(0),
            &Mask::Only(vec![stone]),
            &Pattern::single(brick),
        )
        .unwrap();
    assert_eq!(rsum.changed, 2);
    assert_eq!(world.block(BlockPos::new(3, 0, 0)), Some(brick));
    assert_eq!(world.block(BlockPos::new(-3, 0, 0)), Some(brick));
    let rundone = session.exec_undo(&mut world, 1).unwrap();
    assert_eq!(rundone.changed, 2);
    assert_eq!(world.block(BlockPos::new(3, 0, 0)), Some(stone));
    assert_eq!(world.block(BlockPos::new(-3, 0, 0)), Some(stone));
}
