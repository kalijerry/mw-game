//! 信号电路：右键拉杆，隔着线点灯、开门，元件右键换设置，框选封装芯片，存档重开后接着运行。
//! 元件都用默认朝向（正面朝北），信号向南送。
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::build_tool::BuildCommand;
use mw_player::FrameInput;
use mw_world::{BlockRegistry, AIR};

type Rel = [i32; 3];

fn name(b: &Stepper, rel: Rel) -> String {
    let id = b.game.block(b.at(rel[0], rel[1], rel[2])).expect("已载入");
    b.game.registry().def(id).unwrap().name.clone()
}

/// 准星对准 `rel` 那格实际形状的中心。
fn aim_at(b: &mut Stepper, rel: Rel) {
    let p = b.at(rel[0], rel[1], rel[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
}

fn click(b: &mut Stepper, rel: Rel) {
    aim_at(b, rel);
    b.click().unwrap();
}

/// 走到 `rel` 变成 `want`。
fn becomes(b: &mut Stepper, rel: Rel, want: &str) {
    b.beats_until(want, 100, |b| name(b, rel) == want).unwrap();
}

/// 走两秒后 `rel` 仍是 `want`。
fn stays(b: &mut Stepper, rel: Rel, want: &str, why: &str) {
    b.beats(40).unwrap();
    b.sync(b.at(rel[0], rel[1], rel[2])).unwrap();
    assert_eq!(name(b, rel), want, "{why}");
}

fn place(b: &mut Stepper, parts: &[(Rel, &str)]) {
    for &(rel, block) in parts {
        b.set(rel, &format!("base:{block}")).unwrap();
    }
}

#[test]
fn a_lever_drives_lamp_and_door_and_the_latch_survives_a_reload() {
    const LEVER: Rel = [-1, 0, -2];
    const LAMP: Rel = [-1, 0, 2];
    const LOWER: Rel = [-2, 0, -2];
    const UPPER: Rel = [-2, 1, -2];
    const DELAY: Rel = [2, 0, -2];
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    place(
        &mut b,
        &[
            (LEVER, "lever"),
            ([-1, 0, -1], "signal_wire"),
            ([-1, 0, 0], "signal_latch"),
            ([-1, 0, 1], "signal_wire"),
            (LAMP, "signal_lamp"),
            (LOWER, "wooden_door_lower_closed"),
            (UPPER, "wooden_door_upper_closed"),
            (DELAY, "signal_delay"),
        ],
    );
    stays(&mut b, LAMP, "base:signal_lamp", "还没拉");

    click(&mut b, LEVER);
    becomes(&mut b, LEVER, "base:lever_on");
    becomes(&mut b, LAMP, "base:signal_lamp_on");
    becomes(&mut b, UPPER, "base:wooden_door_upper_open");

    click(&mut b, LEVER);
    becomes(&mut b, LOWER, "base:wooden_door_lower_closed");
    stays(&mut b, LAMP, "base:signal_lamp_on", "锁存还记着");

    click(&mut b, DELAY);
    becomes(&mut b, DELAY, "base:signal_delay_2");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    becomes(&mut b, LAMP, "base:signal_lamp_on");
    // 重开后灯仍由锁存供着：拆掉中间的线才熄。
    place(&mut b, &[([-1, 0, 1], "air")]);
    becomes(&mut b, LAMP, "base:signal_lamp");
}

/// 框住 `a` 到 `z`：像玩家那样各对准一次。
fn select(b: &mut Stepper, a: Rel, z: Rel) {
    for corner in [a, z] {
        aim_at(b, corner);
        b.game.request_build(BuildCommand::Corner);
        b.frame(FrameInput::default());
    }
}

#[test]
fn a_boxed_circuit_runs_inside_a_chip_and_its_copy() {
    // 东边一条反相电路，两头是引脚；另有两片空白芯片，北侧接拉杆，南侧接灯。
    const LEFT: Rel = [2, 0, -1];
    const INVERTER: Rel = [2, 0, 0];
    const RIGHT: Rel = [2, 0, 1];
    const FIRST: Rel = [-2, 0, 0];
    const LEVER: Rel = [-2, 0, -1];
    const LAMP: Rel = [-2, 0, 1];
    const SECOND: Rel = [0, 0, 1];
    const SECOND_LAMP: Rel = [0, 0, 2];
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    place(
        &mut b,
        &[
            (LEFT, "signal_pin"),
            (INVERTER, "signal_inverter"),
            (RIGHT, "signal_pin"),
            (FIRST, "signal_chip"),
            (LEVER, "lever"),
            (LAMP, "signal_lamp"),
            (SECOND, "signal_chip"),
            (SECOND_LAMP, "signal_lamp"),
        ],
    );
    b.beats(40).unwrap();
    click(&mut b, FIRST);
    stays(&mut b, FIRST, "base:signal_chip", "没选框时空白芯片不变");

    select(&mut b, LEFT, RIGHT);
    click(&mut b, FIRST);
    becomes(&mut b, FIRST, "base:signal_chip_on");
    // 没有输入，反相后亮。
    becomes(&mut b, LAMP, "base:signal_lamp_on");
    assert_eq!(name(&b, INVERTER), "base:signal_inverter_on", "原电路还在");
    click(&mut b, LEVER);
    becomes(&mut b, LAMP, "base:signal_lamp");

    click(&mut b, FIRST);
    click(&mut b, SECOND);
    becomes(&mut b, SECOND, "base:signal_chip_on");
    becomes(&mut b, SECOND_LAMP, "base:signal_lamp_on");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    becomes(&mut b, FIRST, "base:signal_chip_on");
    click(&mut b, LEVER);
    becomes(&mut b, LAMP, "base:signal_lamp_on");
}

#[test]
fn pulling_a_lever_sets_off_a_charge_at_the_end_of_the_wire() {
    const LEVER: Rel = [-2, 0, 2];
    const CHARGE: Rel = [8, 0, 2];
    const GROUND: Rel = [8, -1, 2];
    let mut w = world(2026);
    let b = &mut w.bench;
    for x in 3..=9 {
        for z in 1..=3 {
            place(b, &[([x, -1, z], "stone")]);
            place(b, &[([x, 0, z], "air"), ([x, 1, z], "air")]);
        }
    }
    for x in -1..8 {
        place(b, &[([x, 0, 2], "signal_wire")]);
    }
    place(b, &[(LEVER, "lever"), (CHARGE, "tnt")]);
    stays(b, CHARGE, "base:tnt", "还没拉");
    click(b, LEVER);
    let charge = b.at(CHARGE[0], CHARGE[1], CHARGE[2]);
    b.beats_until("炸药炸开", 200, |b| b.game.block(charge) == Some(AIR))
        .unwrap();
    b.sync(charge).unwrap();
    let ground = b.at(GROUND[0], GROUND[1], GROUND[2]);
    assert_eq!(b.game.block(ground), Some(AIR), "地面也炸开了");
}
