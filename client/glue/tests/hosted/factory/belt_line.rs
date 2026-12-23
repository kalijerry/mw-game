//! 箱子、机械臂、三格传送带、机械臂、箱子，风轮带动：货要能从一头走到另一头。
use crate::kit::{fill, held, run_ms};
use crate::world;

#[test]
fn arms_and_belts_carry_goods_from_one_chest_to_the_other() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 默认朝向的货往 +z 走。
    let line = [
        "chest",
        "robot_arm",
        "conveyor",
        "conveyor",
        "conveyor",
        "robot_arm",
        "chest",
    ];
    for (z, name) in (-3..).zip(line) {
        b.set([2, 2, z], &format!("base:{name}")).unwrap();
    }
    b.set([3, 2, 0], "base:wind_hub").unwrap();
    let (from, to) = (b.at(2, 2, -3), b.at(2, 2, 3));
    fill(b, from, "iron_ore", 8);
    run_ms(b, 60_000);
    assert_eq!(held(b, from, "iron_ore"), 0);
    assert_eq!(held(b, to, "iron_ore"), 8, "货应当运到另一头");
}
