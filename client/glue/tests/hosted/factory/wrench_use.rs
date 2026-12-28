//! 扳手：右键换朝向（机器里的东西不丢），潜行右键拆下，传动轴换轴向。
use super::machine_kit::{click, frame, order, place, window, INSERT};
use crate::world;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

fn name(b: &mut Stepper, at: BlockPos) -> String {
    b.sync(at).unwrap();
    let id = b.game.block(at).unwrap();
    b.game.registry().def(id).unwrap().name.clone()
}

/// 背包和地上掉落加起来有几个。
fn total(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).unwrap().0;
    let loose = b.game.loose_items().filter(|d| d.item == id);
    b.count(key) + loose.map(|d| d.count).sum::<u32>()
}

/// 蹲下几帧让服务端知道，再点右键。
fn sneak_click(b: &mut Stepper) {
    let mut down = FrameInput::default();
    down.movement.sneak = true;
    // 服务端按上报的位姿认蹲下，蹲着走几拍等它收到。
    for _ in 0..40 {
        frame(b, down);
        b.net.tick().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(click(b, true), None, "扳手右键不开窗");
}

#[test]
fn a_wrench_turns_a_machine_and_keeps_what_is_inside() {
    let mut w = world(91);
    let b = &mut w.bench;
    let at = place(b, [2, 0, 0], "base:press");
    b.hold("iron_ingot", 3).unwrap();
    order(b, at, INSERT, "iron_ingot", 3);
    let held = window(b, at).inputs;
    b.hold("wrench", 1).unwrap();
    b.aim([2.5, 0.5, 0.5]);
    let first = name(b, at);
    assert_eq!(click(b, false), None, "扳手右键不开窗");
    let turned = name(b, at);
    assert_ne!(first, turned);
    assert!(turned.starts_with("base:press"), "{turned}");
    assert_eq!(window(b, at).inputs, held, "换朝向不丢东西");

    sneak_click(b);
    assert_eq!(name(b, at), "base:air");
    b.beats(20).unwrap();
    assert_eq!(total(b, "press"), 1, "机器掉出来");
    assert_eq!(total(b, "iron_ingot"), 3, "里面的料一起掉出来");
}

#[test]
fn a_wrench_turns_a_shaft_and_takes_up_cables() {
    let mut w = world(92);
    let b = &mut w.bench;
    let shaft = place(b, [2, 0, 0], "base:drive_shaft");
    b.hold("wrench", 1).unwrap();
    b.aim([2.5, 0.5, 0.5]);
    for want in [
        "base:drive_shaft:x",
        "base:drive_shaft:z",
        "base:drive_shaft",
    ] {
        assert_eq!(click(b, false), None);
        assert_eq!(name(b, shaft), want);
    }
    sneak_click(b);
    assert_eq!(name(b, shaft), "base:air");
    b.beats(20).unwrap();
    assert_eq!(total(b, "drive_shaft"), 1);

    let cable = place(b, [2, 0, 0], "base:cable");
    b.aim([2.5, 0.5, 0.5]);
    sneak_click(b);
    assert_eq!(name(b, cable), "base:air");
    b.beats(20).unwrap();
    assert_eq!(total(b, "cable"), 1);
}
