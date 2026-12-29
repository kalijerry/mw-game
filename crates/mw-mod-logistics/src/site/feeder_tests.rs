//! 机器喂料漏斗画面标记的定向测试：随游戏时间推进并在下个周期前过期，不留残影。

use super::feeder::{Feeders, Link, SharedRuns, FEEDER_PERIOD_MS};
use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine::{Factory, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec, PowerClient};
use mw_world::BlockPos;
use std::sync::Arc;

#[test]
fn feeder_cargo_places_track_move_for_one_period_and_expire() {
    let grid = Grid::new(GridSpec {
        nodes: 0,
        links: vec![],
        sources: vec![],
        stores: vec![],
    });
    let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
    let feeders = Feeders::new(&mut factory, 8);
    let (hopper, machine) = (BlockPos::new(1, 2, 3), BlockPos::new(2, 2, 3));
    let from: Shared<dyn ItemStore> = Arc::new(std::sync::RwLock::new(Chest::new(4, 64)));
    let to: Shared<dyn ItemStore> = Arc::new(std::sync::RwLock::new(Chest::new(4, 64)));
    from.write().unwrap().give(Stack { item: 3, count: 1 });
    feeders.shared.write().unwrap().links.push(Link {
        hopper,
        from_pos: hopper,
        to_pos: machine,
        from: from.clone(),
        to: to.clone(),
        product: false,
    });
    let mut runner = SharedRuns(feeders.shared.clone());
    runner.step(FEEDER_PERIOD_MS, &[]);
    assert_eq!(from.read().unwrap().held(3), Some(0));
    assert_eq!(to.read().unwrap().held(3), Some(1));
    let start = feeders.cargo_places(FEEDER_PERIOD_MS)[0];
    assert_eq!(start.cell, [1, 2, 3]);
    assert_eq!((start.from, start.to), (Some([1, 2, 3]), Some([2, 2, 3])));
    assert_eq!((start.item, start.permille, start.rate), (3, 0, 2500));
    let mid = feeders.cargo_places(FEEDER_PERIOD_MS + 200);
    assert_eq!(mid[0].permille, 500);
    assert!(feeders.cargo_places(FEEDER_PERIOD_MS * 2).is_empty());
}
