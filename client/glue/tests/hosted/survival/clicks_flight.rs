//! 飞行疾跑与飞行速度条：按键起飞、前进、疾跑，位置经服务端认可并存档。
use crate::{creative, view, world, World};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use std::time::Duration;

/// 客户端一帧、服务端一拍；按实时节奏走，位姿与区块才跟得上。
fn step(b: &mut Stepper, input: FrameInput) {
    b.frame(input);
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(48));
}

fn keys(forward: f32, jump: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            jump,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn idle(b: &mut Stepper, n: usize) {
    for _ in 0..n {
        step(b, FrameInput::default());
    }
}

/// 双击跳跃起飞，按住上升到树冠以上。
fn take_off(b: &mut Stepper) {
    step(b, keys(0., true));
    step(b, keys(0., false));
    step(b, keys(0., true));
    assert!(b.game.flying(), "双击跳跃起飞");
    for _ in 0..36 {
        step(b, keys(0., true));
    }
    idle(b, 12);
    let up = b.game.player().body.pos.y - b.at(0, 0, 0).y as f64;
    assert!(b.game.flying() && up > 9.0, "升到空中：{up}");
}

/// 按住前进（`sprint` 时第一帧按一下疾跑键），加速后量半秒走多远。
fn dash(b: &mut Stepper, sprint: bool) -> f64 {
    let mut first = keys(1., false);
    first.sprint_pressed = sprint;
    step(b, first);
    for _ in 0..13 {
        step(b, keys(1., false));
    }
    let from = b.game.player().body.pos;
    for _ in 0..10 {
        step(b, keys(1., false));
    }
    let to = b.game.player().body.pos;
    (to.x - from.x).hypot(to.z - from.z)
}

/// 松开按键停稳，掉头。
fn turn_back(b: &mut Stepper) {
    idle(b, 12);
    let half = std::f32::consts::PI / b.game.player().cfg.sensitivity;
    step(
        b,
        FrameInput {
            mouse_delta: glam::Vec2::new(half, 0.),
            ..Default::default()
        },
    );
}

/// 存档重开后，服务端记着的水平位置就是客户端刚才所在处。
fn assert_server_has_position(w: World) {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = w;
    idle(&mut b, 30);
    let at = b.game.player().body.pos;
    b.close(&dir).unwrap();
    let b = Stepper::open(&dir, view()).unwrap();
    let saved = b.game.player().body.pos;
    let off = (saved.x - at.x).hypot(saved.z - at.z);
    assert!(off < 1.0, "服务端位置 {saved:?}，客户端 {at:?}");
}

#[test]
fn flight_sprint_doubles_the_speed_until_forward_is_released() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let n = b.net.replies.len();
    b.command("/fly on".into(), |b| b.net.replies.len() > n)
        .unwrap();
    // 桌面端收到 `/fly on` 回执后放行飞行。
    b.game.allow_flight(true);
    take_off(b);
    let normal = dash(b, false);
    assert!((normal - 5.45).abs() < 0.4, "平飞 10.9 格每秒：{normal}");
    turn_back(b);
    let fast = dash(b, true);
    assert!((fast - 10.8).abs() < 0.6, "疾飞 21.6 格每秒：{fast}");
    assert!(b.game.player().body.sprinting);
    turn_back(b);
    let again = dash(b, false);
    assert!((again - normal).abs() < 0.4, "松开前进后疾跑结束：{again}");
    assert!(b.game.flying());
    assert_server_has_position(w);
}

#[test]
fn the_flight_speed_bar_sets_the_speed_and_sprint_doubles_it() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    // 桌面端每帧按身份放行飞行并开启自适应飞行。
    b.game.allow_flight(true);
    b.game.set_cruise(true);
    assert!(b.game.can_tune_flight());
    take_off(b);
    for (bar, sprint, speed) in [(5.0, false, 5.0), (22.0, false, 22.0), (22.0, true, 44.0)] {
        // 速度条松开前后桌面端都是把数值交给这个入口。
        b.game.set_fly_speed(bar);
        let went = dash(b, sprint);
        assert!(
            (went - f64::from(speed) / 2.).abs() < 0.06 * f64::from(speed),
            "条上 {bar}、疾跑 {sprint}：半秒走了 {went}"
        );
        let (shown, auto, _) = b.game.cruise_view().expect("飞行中有速度读数");
        assert!((shown - speed).abs() < 0.5 && !auto, "读数 {shown} {auto}");
        turn_back(b);
    }
    b.game.set_fly_speed(0.0);
    dash(b, false);
    let (shown, auto, _) = b.game.cruise_view().expect("飞行中有速度读数");
    assert!(auto && shown > 12.0, "拨回自动后空旷处自行加速：{shown}");
    assert_server_has_position(w);
}
