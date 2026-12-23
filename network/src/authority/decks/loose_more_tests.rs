//! 整根沙柱、落到火把上、爆炸波及的沙柱：服务端仍按无核心下落体处理。
use super::loose_tests::{block_at, host_3x3, tick, SAND};
use crate::authority::hash_ticket;
use crate::authority::state::AuthorityState;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, ChunkPos, AIR};

const TORCH: BlockId = BlockId(3);
const TNT: BlockId = BlockId(4);

fn bodies(st: &AuthorityState) -> usize {
    st.decks.yard.as_ref().map_or(0, |y| y.fleet.keys().count())
}

/// 走到下落体出现过又全部放回为止，返回同时见过的最多个数。
fn run(st: &mut AuthorityState) -> usize {
    let mut most = 0;
    for _ in 0..160 {
        tick(st, 50);
        most = most.max(bodies(st));
        if most > 0 && bodies(st) == 0 {
            break;
        }
    }
    most
}

#[test]
fn a_sand_column_falls_as_one_body_and_lands_whole() {
    let cells: Vec<_> = (6..=10).map(|y| (BlockPos::new(5, y, 5), SAND)).collect();
    let mut st = host_3x3(&cells);
    assert_eq!(run(&mut st), 1, "整根沙柱应合并为一个下落体");
    assert_eq!(bodies(&st), 0);
    for y in 1..=5 {
        assert_eq!(block_at(&st, BlockPos::new(5, y, 5)), SAND, "第 {y} 层");
    }
    for y in 6..=10 {
        assert_eq!(block_at(&st, BlockPos::new(5, y, 5)), AIR, "原处第 {y} 层");
    }
}

#[test]
fn sand_landing_on_a_torch_breaks_without_drifting() {
    let torch = BlockPos::new(5, 1, 5);
    let start = BlockPos::new(5, 6, 5);
    let mut st = host_3x3(&[(torch, TORCH), (start, SAND)]);
    run(&mut st);
    assert_eq!(bodies(&st), 0);
    assert_eq!(block_at(&st, start), AIR);
    assert_eq!(block_at(&st, torch), TORCH, "火把不得被沙盖掉");
    for x in 4..=6 {
        for z in 4..=6 {
            for y in 1..=3 {
                assert_ne!(block_at(&st, BlockPos::new(x, y, z)), SAND);
            }
        }
    }
}

#[test]
fn a_blast_near_floating_sand_leaves_the_survivors_falling() {
    // 炸药悬在高处，免得连石板地面一起炸穿。
    let bomb = BlockPos::new(5, 9, 5);
    let mut cells = vec![(bomb, TNT)];
    cells.extend((10..=18).map(|y| (BlockPos::new(5, y, 5), SAND)));
    let mut st = host_3x3(&cells);
    // 点炸药的人要对全部区块有改动权。
    let player = PlayerId(1);
    let ticket = hash_ticket(&[1; 32]);
    let all = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z))));
    for (x, y, z) in all {
        let chunk = ChunkPos::new(x, y, z);
        st.grants.grant(ticket, player, 1, chunk).unwrap();
    }
    st.grants.set_admin(player, true);
    let lit = st.ignite_charges(player, &[[bomb.x, bomb.y, bomb.z]], 60);
    assert_eq!(lit.unwrap(), 1);
    assert!(run(&mut st) >= 1, "炸掉支撑后活下来的沙应成体下落");
    assert_eq!(bodies(&st), 0);
}
