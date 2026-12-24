//! 从 `clipboard_safety` 拆出：`errors_for_unloaded_bounds_volume_and_empty_history`、`cut_skips_stateful_and_guarded_blocks_without_poisoning_clipboard`。

use super::*;

#[test]
fn errors_for_unloaded_bounds_volume_and_empty_history() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let mut s = SculptSession::with_max_cells(16);
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    assert_eq!(s.exec_undo(&mut ad, 1), Err(SculptError::EmptyHistory));
    assert_eq!(s.exec_rotate(1), Err(SculptError::NoClipboard));
    assert_eq!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::NoSelection)
    );

    s.set_pos1(BlockPos::new(0, 0, 0));
    s.set_pos2(BlockPos::new(10, 10, 10));
    assert!(matches!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::TooLarge { max: 16, .. })
    ));

    s.set_pos1(BlockPos::new(20, 0, 0));
    s.set_pos2(BlockPos::new(21, 0, 0));
    assert_eq!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::UnloadedChunk(ChunkPos::new(1, 0, 0)))
    );

    s.set_pos1(BlockPos::new(0, 5000, 0));
    s.set_pos2(BlockPos::new(0, 5000, 0));
    assert_eq!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::OutOfBounds)
    );

    // 历史深度上限
    let mut h = History::new(2);
    for i in 0..5 {
        h.push(mw_sculpt::EditRecord {
            label: format!("e{i}"),
            changes: vec![mw_sculpt::Change {
                pos: BlockPos::new(i, 0, 0),
                old: AIR,
                new: tw.stone,
            }],
        });
    }
    assert_eq!(h.undo_len(), 2);
}

#[test]
fn cut_skips_stateful_and_guarded_blocks_without_poisoning_clipboard() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let (p_stone, p_chest, p_guarded, p_dirt) = (
        BlockPos::new(1, 0, 1),
        BlockPos::new(2, 0, 1),
        BlockPos::new(3, 0, 1),
        BlockPos::new(4, 0, 1),
    );
    tw.world.set_block(p_stone, tw.stone);
    tw.world.set_block(p_chest, tw.chest);
    tw.world.set_block(p_guarded, tw.brick);
    tw.world.set_block(p_dirt, tw.dirt);
    tw.world.set_edit_check(move |p| p != p_guarded);

    let mut s = SculptSession::new();
    s.set_pos1(p_stone);
    s.set_pos2(p_dirt);
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    let cut = s.exec_cut(&mut ad, p_stone).unwrap();
    assert_eq!((cut.changed, cut.skipped_stateful), (2, 2));
    assert_eq!(ad.block(p_stone), Some(AIR));
    assert_eq!(ad.block(p_chest), Some(tw.chest));
    assert_eq!(ad.block(p_guarded), Some(tw.brick));
    assert_eq!(ad.block(p_dirt), Some(AIR));
    let clip = s.clipboard().unwrap();
    assert_eq!(clip.cells, vec![tw.stone, AIR, AIR, tw.dirt]);

    let dst = BlockPos::new(1, 0, 5);
    let existing = dst.offset([1, 0, 0]);
    ad.apply_batch(&[(existing, tw.brick)]);
    // ignore_air = true 保留目标原有方块；false 写入空气且不报 StatefulBlock
    let p1 = s.exec_paste(&mut ad, dst, true).unwrap();
    assert_eq!(p1.changed, 2);
    assert_eq!(ad.block(dst), Some(tw.stone));
    assert_eq!(ad.block(existing), Some(tw.brick));
    assert_eq!(ad.block(dst.offset([3, 0, 0])), Some(tw.dirt));

    let p2 = s.exec_paste(&mut ad, dst, false).unwrap();
    assert_eq!(p2.changed, 1);
    assert_eq!(ad.block(existing), Some(AIR));
    assert_eq!(ad.block(dst.offset([2, 0, 0])), Some(AIR));

    // 对称撤销 / 重做（paste(false) -> paste(true) -> cut）
    s.exec_undo(&mut ad, 2).unwrap();
    assert_eq!(ad.block(dst), Some(AIR));
    assert_eq!(ad.block(existing), Some(tw.brick));
    assert_eq!(ad.block(dst.offset([3, 0, 0])), Some(AIR));
    s.exec_undo(&mut ad, 1).unwrap();
    assert_eq!(ad.block(p_stone), Some(tw.stone));
    assert_eq!(ad.block(p_chest), Some(tw.chest));
    assert_eq!(ad.block(p_guarded), Some(tw.brick));
    assert_eq!(ad.block(p_dirt), Some(tw.dirt));
    s.exec_redo(&mut ad, 1).unwrap();
    assert_eq!(ad.block(p_stone), Some(AIR));
    assert_eq!(ad.block(p_chest), Some(tw.chest));
    assert_eq!(ad.block(p_guarded), Some(tw.brick));
    assert_eq!(ad.block(p_dirt), Some(AIR));
    s.exec_redo(&mut ad, 2).unwrap();
    assert_eq!(ad.block(dst), Some(tw.stone));
    assert_eq!(ad.block(existing), Some(AIR));
    assert_eq!(ad.block(dst.offset([3, 0, 0])), Some(tw.dirt));
}
