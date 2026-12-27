//! 连锁并入点中格的差量：掉落、工具磨损与中途停手。
mod basekit;

use basekit::terrain::{DIRT, STONE};
use basekit::*;
use mw_actions::base::BaseStages;
use mw_actions::chain::{extend, Extended, Request};
use mw_actions::enchant::{DigState, DigWorld};
use mw_actions::Action;
use mw_world::{BlockId, Coord};
use std::sync::Arc;

const FACE: u8 = 5;

fn row(w: &mut World, block: BlockId) -> Vec<[Coord; 3]> {
    let cells: Vec<_> = (1..=5)
        .map(|x| [AHEAD[0] + x, AHEAD[1], AHEAD[2]])
        .collect();
    w.put_block(AHEAD, block);
    for &pos in &cells {
        w.put_block(pos, block);
    }
    cells
}

/// 挖 [`AHEAD`] 并带出 `cells`，返回带出的格子和合并后的差量。
fn run(w: &mut World, cells: &[[Coord; 3]]) -> (Vec<Extended>, BaseStages) {
    let dig = Action::Break {
        pos: AHEAD,
        face: FACE,
    };
    let req = w.request(ME, dig);
    let mut stages = w.check(&req).unwrap().stages;
    let world = DigWorld {
        seed: 1,
        now_ms: req.now_ms,
        recipes: Arc::default(),
    };
    let req = Request {
        player: ME,
        origin: AHEAD,
        face: FACE,
        cells,
        spent: None,
        world: &world,
    };
    let done = extend(&w.views(), req, &mut DigState::default(), &mut stages);
    (done, stages)
}

#[test]
fn every_extra_cell_drops_its_own_block() {
    let mut w = World::new();
    let cells = row(&mut w, DIRT);
    let (done, stages) = run(&mut w, &cells);
    assert_eq!(done.len(), 5);
    // 点中格和五个带出格各一堆。
    assert_eq!(stages.drops.spawns().len(), 6);
}

#[test]
fn wearing_the_tool_out_midway_stops_there() {
    let mut w = World::new();
    // 石镐耐久 3：点中格用 1，只够再带 2 格。
    w.join(ME, &[("pick_stone", 1)]);
    let cells = row(&mut w, STONE);
    let (done, stages) = run(&mut w, &cells);
    assert_eq!(done.len(), 2);
    assert_eq!(stages.drops.spawns().len(), 3);
}

#[test]
fn a_tool_broken_by_the_first_cell_takes_nothing_more() {
    let mut w = World::new();
    w.join(ME, &[("pick_frail", 1)]);
    let cells = row(&mut w, STONE);
    assert!(run(&mut w, &cells).0.is_empty());
}

#[test]
fn another_block_kind_or_the_wrong_tool_is_left_alone() {
    let mut w = World::new();
    let cells = row(&mut w, DIRT);
    w.put_block(cells[2], STONE);
    assert_eq!(run(&mut w, &cells).0.len(), 2);
    // 徒手挖石头能拆但没有掉落，不连锁。
    let cells = row(&mut w, STONE);
    assert!(run(&mut w, &cells).0.is_empty());
}
