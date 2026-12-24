//! 人站在车里，车急停或整辆往下掉：冰面上往前滑但穿不过舱壁，下落时脚下没有假的支撑。
use super::carry::{corner, drive, moving, plain};
use crate::World;
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_play::RemoteCmd;
use mw_player::FrameInput;
use mw_world::BlockPos;
use std::time::Duration;

/// 走一拍，过真的 50 毫秒。
pub(super) fn beat(b: &mut Stepper) {
    b.frame(FrameInput::default());
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(50));
}

/// 摆好一批方块，坐标相对 `core`。
pub(super) fn build(b: &Stepper, core: BlockPos, parts: Vec<([i32; 3], &'static str)>) {
    let set = move |scene: &mut Scene<'_>| {
        for (at, name) in parts {
            let p = core.offset(at);
            scene.put([p.x, p.y, p.z], name).unwrap();
        }
        scene.land().unwrap();
    };
    b.net.stage(set).unwrap();
}

/// 从 `core` 出发，出发的人坐在驾驶座上。
pub(super) fn launch(b: &mut Stepper, core: BlockPos) {
    let pos = [core.x, core.y, core.z];
    let cmd = RemoteCmd::Vehicle { op: 0, id: 0, pos };
    let key = b.net.command(cmd).unwrap();
    b.settle().unwrap();
    b.net.outcomes.remove(&key).unwrap().expect("出发");
    b.until("坐在车上", |b| b.game.driving().is_some()).unwrap();
}

pub(super) fn get_up(b: &mut Stepper) {
    b.frame(moving(0.0, true));
    b.until("离座", |b| b.game.driving().is_none()).unwrap();
}

/// 前后长、中间三列是 `floor` 的车，车头有一道石墙。开起来以后离座，返回人往前滑了多远。
fn slide_on(floor: &'static str) -> f64 {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    let mut parts = Vec::new();
    for x in -2i32..=2 {
        for z in -7i32..=2 {
            let block = match (x, z) {
                (0, 0) => "base:vehicle_core:south",
                (2 | -2, 0) => "base:vehicle_engine",
                _ if (-6..=0).contains(&z) && x.abs() <= 1 => floor,
                _ => "base:planks",
            };
            parts.push(([x, 0, z], block));
            if matches!((x.abs(), z), (2, 2 | -7)) {
                parts.push(([x, -1, z], "base:vehicle_wheel"));
            }
        }
    }
    parts.extend((-1..=1).map(|x| ([x, 1, -7], "base:stone")));
    // 轮子踩在草皮上，不能埋进去：埋着出发会把冰面震碎。
    let core = b.at(3, 2, -4);
    build(&b, core, parts);
    launch(&mut b, core);
    let key = b.game.vehicles()[0];
    b.beats(20).unwrap();
    drive(&mut b, 40);
    let speed = b.game.vehicle_pose(key).unwrap().velocity[2];
    assert!(speed < -2.0, "没开起来：{speed}");
    get_up(&mut b);
    b.beats_until("离座后站在车上", 20, |b| b.game.on_space().is_some())
        .unwrap();
    let start = b.game.on_space().unwrap().1.z;
    let mut front = start;
    for _ in 0..60 {
        beat(&mut b);
        let (on, at) = b.game.on_space().expect("还在车上");
        assert_eq!(on, key);
        // 墙的里面在 z = -6，人半宽 0.3。
        assert!(at.z >= -6.0 + 0.29, "穿进了前舱壁：{at}");
        front = front.min(at.z);
    }
    start - front
}

#[test]
fn braking_slides_a_standing_player_on_ice_but_not_through_the_wall() {
    let [ice, wood] = ["base:ice", "base:planks"].map(slide_on);
    println!("冰面滑了 {ice}，木板滑了 {wood}");
    assert!(ice > 0.3, "冰面上要往前滑：{ice}");
    assert!(wood < ice / 2.0, "木板上站得住：{wood}，冰面 {ice}");
}

#[test]
fn a_falling_deck_gives_no_false_support() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    let core = b.at(3, 60, -4);
    let mut parts = Vec::new();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x.abs(), z.abs()) {
                (0, 0) => "base:vehicle_core:south",
                (1, 0) => "base:vehicle_engine",
                _ => "base:planks",
            };
            parts.push(([x, 0, z], block));
            if (x.abs(), z.abs()) == (2, 2) {
                parts.push(([x, -1, z], "base:vehicle_wheel"));
            }
        }
    }
    build(&b, core, parts);
    let up = corner(&b) + glam::Vec3::new(4.5, 61.0, -2.5);
    b.command(format!("/tp {} {} {}", up.x, up.y, up.z), |b| {
        b.game.player().body.on_ground && b.game.player().body.pos.y as f32 > up.y - 0.5
    })
    .unwrap();
    launch(&mut b, core);
    // 等服务端记下人已经坐上去，不然起身会被退回出发前站的地方。
    for _ in 0..5 {
        beat(&mut b);
    }
    get_up(&mut b);
    let key = b.game.vehicles()[0];
    b.beats_until("踩在车上", 20, |b| b.game.on_space().is_some())
        .unwrap();
    for _ in 0..2 {
        beat(&mut b);
    }
    for _ in 0..8 {
        beat(&mut b);
        let fall = b.game.vehicle_pose(key).unwrap().velocity[1];
        let me = &b.game.player().body;
        let load = me.contact.as_ref().map_or(0.0, |c| c.normal_load);
        assert!(b.game.on_space().is_some(), "人还在车上");
        assert!(fall < -3.0, "还没落地：{fall}");
        assert!((f64::from(me.vel.y) - fall).abs() < 1.0, "跟着车一起落");
        // 站在地上是 20。空气阻力让车落得比自由下落慢一点，脚下只剩这一点。
        assert!(load < 8.0, "下落时脚下还托着：{load}，车 {fall}");
    }
}
