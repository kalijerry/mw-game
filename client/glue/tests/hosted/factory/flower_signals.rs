//! 光束探测器和转台接信号电路：读数点灯，拉杆让转台转向。
use super::flower_kit::{act, fill_box, give, row, INSERT};
use crate::kit::{fill, run_ms};
use crate::world;
use mw_net_glue::Stepper;
use mw_world::{BlockPos, BlockRegistry};

fn lit(b: &Stepper, at: BlockPos) -> bool {
    let id = b.game.block(at).expect("已载入");
    b.game.registry().def(id).unwrap().name == "base:signal_lamp_on"
}

#[test]
fn the_detector_lights_a_lamp_while_power_flows() {
    let mut w = world(947);
    let b = &mut w.bench;
    // 整条线架在头顶，下面空着，免得挡住从下面往炉里放料的视线；只给信号线和灯垫地。
    fill_box(b, [-5, 5], [4, 4], [0, 2], "base:air");
    let at = |x: i32, z: i32| [x - 4, 4, z];
    b.set(at(0, 1), "base:chest").unwrap();
    for z in [1, 2] {
        b.set([0, 3, z], "base:stone").unwrap();
    }
    for (rel, name) in [
        (at(0, 0), "base:chaff_burner"),
        (at(1, 0), "base:beam_relay"),
        (at(4, 0), "base:beam_detector"),
        (at(6, 0), "base:beam_relay"),
        (at(7, 0), "base:cable"),
        (at(8, 0), "base:essence_furnace"),
        (at(4, 1), "base:signal_wire"),
        (at(4, 2), "base:signal_lamp"),
    ] {
        b.set(rel, name).unwrap();
    }
    let (lamp, chest) = (b.at(0, 4, 2), b.at(-4, 4, 1));
    let (detector, furnace) = (b.at(0, 4, 0), b.at(4, 4, 0));
    run_ms(b, 2000);
    b.sync(lamp).unwrap();
    assert!(!lit(b, lamp), "没电流不亮");

    fill(b, chest, "straw", 64);
    give(b, "log", 8);
    act(b, furnace, INSERT, "log", 8);
    let mut seen = false;
    for _ in 0..200 {
        run_ms(b, 50);
        seen |= lit(b, lamp);
    }
    b.sync(lamp).unwrap();
    seen |= lit(b, lamp);
    assert!(seen, "送电时探测器点灯");
    assert!(row(b, detector, "beam_signal").is_some());
}

#[test]
fn a_pulse_turns_the_turntable_to_the_next_direction() {
    let mut w = world(948);
    let b = &mut w.bench;
    fill_box(b, [-4, 3], [4, 4], [0, 4], "base:air");
    for (rel, name) in [
        ([0, 4, 0], "base:beam_turntable"),
        ([2, 4, 0], "base:beam_relay"),
        ([0, 4, 4], "base:beam_relay"),
    ] {
        b.set(rel, name).unwrap();
    }
    let table = b.at(0, 4, 0);
    run_ms(b, 2000);
    assert_eq!(row(b, table, "beam_link").as_deref(), Some("2"));

    // 拉杆要有东西垫着，否则会掉。
    b.set([-1, 3, 0], "base:stone").unwrap();
    b.set([-1, 4, 0], "base:lever_on").unwrap();
    run_ms(b, 3000);
    assert_eq!(row(b, table, "beam_link").as_deref(), Some("4"));
    // 拉杆一直开着只算一次。
    run_ms(b, 3000);
    assert_eq!(row(b, table, "beam_link").as_deref(), Some("4"));
}
