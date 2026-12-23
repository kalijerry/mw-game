//! 右键遗迹封门：要对应能级的切割工具。
use super::life_campfire::{aim_block, select};
use crate::{right_click, world};
use mw_play::i18n::tr_args;
use mw_world::AIR;

const DOOR: [i32; 3] = [1, 0, 0];

#[test]
fn a_ruin_door_opens_only_for_a_high_enough_cutting_tool() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("cut_tool_t1", 1).unwrap();
    b.hold("cut_tool_t2", 1).unwrap();
    b.hold("iron_pick", 1).unwrap();
    b.set(DOOR, "base:ruin_door_t2").unwrap();
    let at = b.at(1, 0, 0);
    let shut = b.block_id("base:ruin_door_t2");
    let need = tr_args("play.ruin.door.need_level", &[("level", "2")]);

    aim_block(b, DOOR);
    right_click(b, at);
    assert_eq!(b.game.block(at), Some(shut), "镐打不开");

    b.net.told.clear();
    select(b, "cut_tool_t1");
    aim_block(b, DOOR);
    right_click(b, at);
    assert_eq!(b.game.block(at), Some(shut), "1 级打不开 2 级门");
    b.until("能级提示", |b| b.net.told.contains(&need)).unwrap();

    select(b, "cut_tool_t2");
    aim_block(b, DOOR);
    right_click(b, at);
    assert_eq!(b.game.block(at), Some(AIR));
    b.until("切开提示", |b| {
        b.net.told.iter().any(|t| t == "已切开遗迹封门")
    })
    .unwrap();
}
