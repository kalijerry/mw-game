//! 吸物箱从真实方块事件和玩家输入进入单机模拟，在掉落实体与共享箱子之间转移。
#![cfg(feature = "factory")]

mod actions_kit;

use actions_kit::Rig;
use mw_play::Mode;
use mw_world::BlockPos;

fn nearby(at: BlockPos, dx: f32) -> [f32; 3] {
    [at.x as f32 + dx + 0.5, at.y as f32 + 1.5, at.z as f32 + 0.5]
}

#[test]
fn first_frame_counts_toward_the_period_and_disabled_logistics_cannot_absorb() {
    let mut rig = Rig::new(Mode::Survival);
    let at = rig.floor;
    rig.game
        .set_block(at, rig.block("base:chest_vacuum"))
        .unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 1.), "coal", 2));
    rig.game.frame(&Default::default(), 0.5);
    let chest = rig.game.chest_at(at).unwrap();
    assert_eq!(chest.read().unwrap().total(), 2);
    rig.game.set_vacuum_filter(at, Some(vec![])).unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 1.), "coal", 3));
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 2);
    rig.game.set_vacuum_filter(at, None).unwrap();
    rig.game
        .disable_module(mw_mod_logistics::LOGISTICS_ID)
        .unwrap();
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 2);
    assert_eq!(rig.game.loose_items().next().unwrap().count, 3);
}
