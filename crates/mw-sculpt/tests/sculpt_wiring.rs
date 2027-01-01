//! `mw-sculpt` 跨模块接线集成测试：选区变换、原子拒收、历史回滚、远坐标确定性与多区块管线。

use std::collections::{BTreeMap, BTreeSet};

use mw_sculpt::{
    check_bounds, check_region_bounds, check_region_size, commit_edits, mirror_region, plan_set,
    BrushKind, Direction, History, Mask, MirrorAxis, Pattern, Region, SculptError, SculptSession,
    SculptWorld, WorldAdapter, MAX_ABS_XZ, MAX_ABS_Y,
};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Coord, Registry, World, AIR,
};

struct MockWorld {
    cells: BTreeMap<BlockPos, BlockId>,
    unloaded: BTreeSet<ChunkPos>,
    stateful: BTreeSet<BlockId>,
    protected: BTreeSet<BlockPos>,
}

impl MockWorld {
    fn new(stateful: &[BlockId]) -> Self {
        Self {
            cells: BTreeMap::new(),
            unloaded: BTreeSet::new(),
            stateful: stateful.iter().copied().collect(),
            protected: BTreeSet::new(),
        }
    }
}

impl SculptWorld for MockWorld {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        (!self.unloaded.contains(&pos.chunk()))
            .then(|| self.cells.get(&pos).copied().unwrap_or(AIR))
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
    fn may_edit(&self, pos: BlockPos) -> bool {
        !self.protected.contains(&pos)
    }
    fn apply_batch(&mut self, edits: &[(BlockPos, BlockId)]) -> usize {
        edits.iter().fold(0, |acc, &(pos, id)| {
            acc + usize::from(self.cells.insert(pos, id).unwrap_or(AIR) != id)
        })
    }
}

fn make_world(chunks: &[(Coord, Coord, Coord)]) -> (Registry, World, BlockId, BlockId, BlockId) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let dirt = reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
    let brick = reg.register(BlockDef::solid("base:brick", 3)).unwrap();
    let mut world = World::new();
    for &(x, y, z) in chunks {
        world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
    }
    (reg, world, stone, dirt, brick)
}

#[test]
fn session_selection_transforms_wire_into_edit_and_clear() {
    let (reg, mut world, stone, dirt, brick) = make_world(&[(0, 0, 0)]);
    let mut s = SculptSession::new();
    assert!(!s.wand_active());
    s.set_wand(true);
    assert!(s.wand_active() && s.brush().is_none());

    // 仅设置单角点时选区操作必须拒收。
    let p = BlockPos::new;
    s.set_pos1(p(2, 0, 2));
    assert!(s.region().is_none());
    assert_eq!(s.expand(1, Direction::East), Err(SculptError::NoSelection));
    assert_eq!(s.shift(1, Direction::Up), Err(SculptError::NoSelection));

    s.set_pos2(p(4, 2, 4));
    let rg = Region::from_corners;
    assert_eq!(s.expand(1, Direction::East), Ok(rg(p(2, 0, 2), p(5, 2, 4))));
    assert_eq!(
        s.contract(1, Direction::West),
        Ok(rg(p(2, 0, 2), p(4, 2, 4)))
    );
    assert_eq!(s.shift(1, Direction::Up), Ok(rg(p(2, 1, 2), p(4, 3, 4))));
    assert_eq!(s.inset(1, true), Ok(rg(p(3, 1, 3), p(3, 3, 3))));
    assert_eq!(s.outset(1, true), Ok(rg(p(2, 1, 2), p(4, 3, 4))));

    let mut ad = WorldAdapter::new(&mut world, &reg);
    let sp = Pattern::single(stone);
    assert_eq!(s.exec_set(&mut ad, &sp).unwrap().changed, 27);
    let mask = Mask::Only(vec![stone]);
    let dp = Pattern::single(dirt);
    assert_eq!(s.exec_replace(&mut ad, &mask, &dp).unwrap().changed, 27);
    assert_eq!(s.distr(&ad).unwrap(), vec![(dirt, 27)]);

    s.exec_undo(&mut ad, 1).unwrap();
    assert_eq!((s.undo_len(), s.redo_len()), (1, 1));
    s.clear_history();
    assert_eq!((s.undo_len(), s.redo_len()), (0, 0));
    s.clear_selection();
    assert!(s.region().is_none());

    let bp = Pattern::single(brick);
    s.set_brush(Some(BrushKind::Sphere {
        pattern: bp,
        radius: 1,
    }));
    assert!(matches!(
        s.brush(),
        Some(BrushKind::Sphere { radius: 1, .. })
    ));
}

#[test]
fn commit_edits_dedup_atomic_rejection_and_zero_steps() {
    let (stone, dirt, chest) = (BlockId(1), BlockId(2), BlockId(3));
    let mut w = MockWorld::new(&[chest]);
    let mut h = History::new(8);
    let (p1, p2, p3) = (
        BlockPos::new(1, 0, 1),
        BlockPos::new(2, 0, 1),
        BlockPos::new(3, 0, 1),
    );

    // 重复坐标以后写为准：最终等同于原方块时不入历史。
    let noop = commit_edits(&mut w, &[(p1, stone), (p1, AIR)], "c", &mut h, 16).unwrap();
    assert_eq!((noop.changed, noop.total, h.undo_len()), (0, 1, 0));

    let e = [(p1, stone), (p2, stone), (p1, dirt)];
    let dedup = commit_edits(&mut w, &e, "d", &mut h, 16).unwrap();
    assert_eq!((dedup.changed, dedup.total, h.undo_len()), (2, 2, 1));
    assert_eq!((w.block(p1), w.block(p2)), (Some(dirt), Some(stone)));

    // 批次内含非法项时原子拒收，世界与历史保持不变。
    let bad_state = commit_edits(&mut w, &[(p3, stone), (p2, chest)], "s", &mut h, 16);
    assert_eq!(bad_state, Err(SculptError::StatefulBlock(p2)));
    let ul = BlockPos::new(40, 0, 0);
    w.unloaded.insert(ul.chunk());
    let bad_chunk = commit_edits(&mut w, &[(p3, stone), (ul, stone)], "u", &mut h, 16);
    assert_eq!(bad_chunk, Err(SculptError::UnloadedChunk(ul.chunk())));
    let oob = BlockPos::new(0, MAX_ABS_Y as Coord + 1, 0);
    let bad_b = commit_edits(&mut w, &[(p3, stone), (oob, stone)], "b", &mut h, 16);
    assert_eq!(bad_b, Err(SculptError::OutOfBounds));
    assert_eq!((w.block(p3), h.undo_len()), (Some(AIR), 1));
    let big = commit_edits(&mut w, &[(p1, stone), (p2, stone)], "t", &mut h, 1);
    assert!(matches!(
        big,
        Err(SculptError::TooLarge { cells: 2, max: 1 })
    ));

    let mut s = SculptSession::new();
    assert!(matches!(
        s.exec_undo(&mut w, 0),
        Err(SculptError::InvalidParam(_))
    ));
    assert!(matches!(
        s.exec_redo(&mut w, 0),
        Err(SculptError::InvalidParam(_))
    ));
}

#[test]
fn undo_skips_newly_protected_and_redo_rolls_back_on_unloaded_chunk() {
    let stone = BlockId(1);
    let mut w = MockWorld::new(&[]);
    let mut s = SculptSession::new();
    let (p1, p2) = (BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0));
    s.set_pos1(p1);
    s.set_pos2(p2);
    s.exec_set(&mut w, &Pattern::single(stone)).unwrap();

    // p2 被宿主改为禁写后，撤销应跳过 p2 并恢复 p1。
    w.protected.insert(p2);
    let undone = s.exec_undo(&mut w, 1).unwrap();
    assert_eq!((undone.changed, undone.skipped_stateful), (1, 1));
    assert_eq!((w.block(p1), w.block(p2)), (Some(AIR), Some(stone)));
    assert_eq!((s.undo_len(), s.redo_len()), (0, 1));

    // 重做前卸载目标区块，重做失败并把记录放回重做栈。
    w.unloaded.insert(p1.chunk());
    assert_eq!(
        s.exec_redo(&mut w, 1),
        Err(SculptError::UnloadedChunk(p1.chunk()))
    );
    assert_eq!((s.undo_len(), s.redo_len()), (0, 1));

    w.unloaded.clear();
    w.protected.clear();
    assert_eq!(s.exec_redo(&mut w, 1).unwrap().changed, 1);
    assert_eq!(
        (w.block(p1), s.undo_len(), s.redo_len()),
        (Some(stone), 1, 0)
    );
}

#[test]
fn far_64bit_coord_pipeline_and_determinism() {
    let (bx, bz): (Coord, Coord) = (40_000_000, -40_000_000);
    let axis = MirrorAxis::X(bx);
    let r = Region::from_corners(
        BlockPos::new(bx + 2, 0, bz),
        BlockPos::new(bx + 4, 1, bz + 1),
    );
    assert!(check_region_size(r, 64).is_ok());
    let mr = mirror_region(r, axis).unwrap();
    assert_eq!((mr.min.x, mr.max.x), (bx - 4, bx - 2));
    assert_eq!(
        check_bounds(BlockPos::new(MAX_ABS_XZ + 1, 0, 0)),
        Err(SculptError::OutOfBounds)
    );
    let hi = Region::from_corners(
        BlockPos::new(bx, 0, bz),
        BlockPos::new(bx, MAX_ABS_Y as Coord + 1, bz),
    );
    assert_eq!(check_region_bounds(hi), Err(SculptError::OutOfBounds));

    let mut reg = Registry::new();
    let s_id = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let d_id = reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
    assert_eq!((s_id, d_id), (BlockId(1), BlockId(2)));
    let pat = Pattern::parse(&reg, "60%stone,40%dirt").unwrap();

    // 两次独立执行应得到完全一致的摘要与方块分布。
    let run = || {
        let mut w = MockWorld::new(&[]);
        let mut s = SculptSession::new();
        s.set_pos1(r.min);
        s.set_pos2(r.max);
        let sum = s.exec_set_mirrored(&mut w, axis, &pat).unwrap();
        let snap = w.cells.clone();
        assert_eq!(s.exec_undo(&mut w, 1).unwrap().changed, sum.changed);
        assert!(w.cells.values().all(|&id| id == AIR));
        assert_eq!(plan_set(r, &pat).len(), r.volume() as usize);
        (sum, snap)
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert_eq!(a.0.total, 24);
}

#[test]
fn world_adapter_multi_chunk_clipboard_move_and_determinism() {
    let chunks: &[(Coord, Coord, Coord)] = &[(-1, 0, 0), (0, 0, 0), (1, 0, 0)];
    let run = || {
        let (reg, mut world, stone, _dirt, brick) = make_world(chunks);
        let mut s = SculptSession::new();
        s.set_pos1(BlockPos::new(-1, 0, 1));
        s.set_pos2(BlockPos::new(1, 0, 1));
        let mut ad = WorldAdapter::new(&mut world, &reg);

        s.exec_set(&mut ad, &Pattern::single(stone)).unwrap();
        ad.apply_batch(&[(BlockPos::new(1, 0, 1), brick)]);
        assert_eq!(s.exec_copy(&ad, BlockPos::new(0, 0, 1)).unwrap(), 3);
        s.exec_flip(Direction::East).unwrap();
        s.exec_paste(&mut ad, BlockPos::new(0, 0, 4), true).unwrap();

        let before = (s.pos1(), s.pos2());
        s.exec_move(&mut ad, 0, Direction::East).unwrap();
        assert_eq!((s.pos1(), s.pos2()), before);

        s.exec_stack(&mut ad, 1, Direction::East).unwrap();
        s.set_pos1(BlockPos::new(-2, 0, 0));
        s.set_pos2(BlockPos::new(4, 0, 5));
        let dist = s.distr(&ad).unwrap();
        assert_eq!(world.block(BlockPos::new(-1, 0, 4)), Some(brick));
        assert_eq!(world.block(BlockPos::new(1, 0, 4)), Some(stone));
        dist
    };
    assert_eq!(run(), run());
}
