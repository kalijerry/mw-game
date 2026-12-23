//! `/setblock` 背后的校验与写入：区块没加载、坐标越界、未知方块、带状态的方块都被拒绝，成功的写入会存档。
#[allow(dead_code)]
mod common;
use common::cfg;
use mw_play::VoxelGame;
use mw_player::CellVec;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::time::{Duration, Instant};

fn settled_game() -> VoxelGame {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && (!g.player().body.on_ground || g.teleporting()) {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    // 出生点所在区块和头顶的区块都加载好再返回。
    while Instant::now() < deadline && g.block(probe(&g)).is_none() {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    g
}

fn probe(g: &VoxelGame) -> BlockPos {
    let a = above_player(g);
    BlockPos::new(a.x, a.y, a.z)
}

fn above_player(g: &VoxelGame) -> CellVec {
    let p = g.player().body.pos;
    CellVec::new(
        p.x.floor() as Coord,
        p.y.floor() as Coord + 6,
        p.z.floor() as Coord,
    )
}

#[test]
fn places_a_block_by_short_or_full_name_and_can_clear_it() {
    let mut g = settled_game();
    let at = above_player(&g);
    let name = g.set_block_checked(at, "stone").unwrap();
    assert!(name.ends_with("stone"), "{name}");
    let stone = g.block(BlockPos::new(at.x, at.y, at.z)).unwrap();
    assert_ne!(stone, mw_world::AIR);
    assert_eq!(
        g.set_block_checked(at, &name).unwrap(),
        name,
        "全名同样可用"
    );
    g.set_block_checked(at, "air").unwrap();
    assert_eq!(
        g.block(BlockPos::new(at.x, at.y, at.z)),
        Some(mw_world::AIR)
    );
}

#[test]
fn rejects_bad_targets_with_a_reason() {
    let mut g = settled_game();
    let at = above_player(&g);
    assert!(g
        .set_block_checked(at, "no_such_block")
        .unwrap_err()
        .contains("没有叫"));
    assert!(g
        .set_block_checked(CellVec::new(0, 100_000, 0), "stone")
        .unwrap_err()
        .contains("超出"));
    let far = CellVec::new(at.x + 10_000, at.y, at.z);
    assert!(g
        .set_block_checked(far, "stone")
        .unwrap_err()
        .contains("没有加载"));
}

#[test]
fn refuses_blocks_that_carry_player_state() {
    let mut g = settled_game();
    let at = above_player(&g);
    let chest = "base:chest";
    assert!(g.registry().lookup(chest).is_some());
    assert!(g
        .set_block_checked(at, chest)
        .unwrap_err()
        .contains("内部状态"));
}
