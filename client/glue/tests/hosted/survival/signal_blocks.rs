//! 扩展信号方块的手上操作：铁门两格放下、挖掉只掉一扇，陷阱箱右键能打开。
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{BlockRegistry, AIR};

const FLOOR: [i32; 3] = [-2, -1, 0];
const LOWER: [i32; 3] = [-2, 0, 0];
const UPPER: [i32; 3] = [-2, 1, 0];

fn aim_at(b: &mut Stepper, rel: [i32; 3]) {
    let p = b.at(rel[0], rel[1], rel[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
}

fn id(b: &Stepper, name: &str) -> mw_world::BlockId {
    b.game.registry().lookup(name).unwrap()
}

#[test]
fn an_iron_door_is_placed_and_broken_as_two_halves() {
    let World { bench: mut b, .. } = world(2026);
    let (lower, upper) = (b.at(LOWER[0], 0, 0), b.at(UPPER[0], 1, 0));
    let halves = (
        id(&b, "base:iron_door_lower_closed"),
        id(&b, "base:iron_door_upper_closed"),
    );
    b.hold("iron_door", 1).unwrap();
    aim_at(&mut b, FLOOR);
    b.click().unwrap();
    b.until("铁门两半", |b| {
        (b.game.block(lower), b.game.block(upper)) == (Some(halves.0), Some(halves.1))
    })
    .unwrap();
    b.until("扣一扇", |b| b.count("iron_door") == 0).unwrap();

    b.frame(FrameInput {
        slot_key: Some(1),
        ..Default::default()
    });
    b.settle().unwrap();
    aim_at(&mut b, UPPER);
    b.dig(UPPER).unwrap();
    b.until("两半都没了", |b| {
        (b.game.block(lower), b.game.block(upper)) == (Some(AIR), Some(AIR))
    })
    .unwrap();
}

#[test]
fn a_trapped_chest_opens_on_right_click() {
    let World { bench: mut b, .. } = world(2026);
    let at = b.at(LOWER[0], 0, 0);
    let chest = id(&b, "base:trapped_chest");
    b.hold("trapped_chest", 1).unwrap();
    aim_at(&mut b, FLOOR);
    b.click().unwrap();
    b.until("放下陷阱箱", |b| b.game.block(at) == Some(chest))
        .unwrap();
    b.settle().unwrap();
    aim_at(&mut b, LOWER);
    b.click().unwrap();
    b.until("拿到箱子内容", |b| b.game.chest_at(at).is_some())
        .unwrap();
}
