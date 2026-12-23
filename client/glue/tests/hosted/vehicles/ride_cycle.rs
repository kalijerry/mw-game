//! 矿车走一整圈：放下、上去、往前走、潜行下来、左键收回。
use crate::{world, World};
use glam::DVec3;
use mw_net_glue::Stepper;
use mw_play::vehicles::CART_KIND;
use mw_player::{FrameInput, MoveInput};

fn fill(b: &mut Stepper, from: [i32; 3], to: [i32; 3], block: &str) {
    for x in from[0]..=to[0] {
        for y in from[1]..=to[1] {
            for z in from[2]..=to[2] {
                b.set([x, y, z], block).unwrap();
            }
        }
    }
}

fn pos_of(b: &Stepper, kind: &str) -> Option<DVec3> {
    let all = b.game.actor_instances(1.0);
    all.iter()
        .find(|a| a.kind_name == kind)
        .map(|a| DVec3::from(a.pos))
}

/// 准星对准载具实体。
fn aim_at_actor(b: &mut Stepper, kind: &str, lift: f32) {
    let at = pos_of(b, kind).unwrap() + DVec3::Y * f64::from(lift);
    let o = b.at(0, 0, 0);
    let from = DVec3::new(o.x as f64, o.y as f64, o.z as f64);
    b.aim((at - from).as_vec3().to_array());
}

/// 带着输入走 `n` 拍，服务端同步推进。服务端按墙钟判走得快不快，一拍要真的过这么久。
fn drive(b: &mut Stepper, movement: MoveInput, n: usize) {
    for _ in 0..n {
        b.frame(FrameInput {
            movement,
            ..Default::default()
        });
        b.net.tick().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// 放下手里的 `item`，上去走一段，下来再收回。返回载具走了多远。
fn ride_once(b: &mut Stepper, item: &str, kind: &str, aim: [f32; 3]) -> f64 {
    b.hold(item, 1).unwrap();
    b.aim(aim);
    b.click().unwrap();
    b.until("放下了", |b| {
        pos_of(b, kind).is_some() && b.count(item) == 0
    })
    .unwrap();
    b.beats(20).unwrap();
    aim_at_actor(b, kind, 0.2);
    b.click().unwrap();
    b.beats_until("上去了", 100, |b| b.game.riding().is_some())
        .unwrap();
    b.beats(20).unwrap();
    let from = pos_of(b, kind).unwrap();
    let forward = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    drive(b, forward, 60);
    b.beats(20).unwrap();
    let to = pos_of(b, kind).unwrap();
    let rider = b.game.player().body.pos;
    assert!(to.distance(rider) < 1.0, "人在载具上：{to} {rider}");
    let sneak = MoveInput {
        sneak: true,
        ..Default::default()
    };
    drive(b, sneak, 2);
    b.beats_until("下来了", 100, |b| b.game.riding().is_none())
        .unwrap();
    b.beats(30).unwrap();
    aim_at_actor(b, kind, 0.2);
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.beats_until("收回背包", 100, |b| {
        pos_of(b, kind).is_none() && b.count(item) == 1
    })
    .unwrap();
    from.distance(to)
}

#[test]
fn a_cart_is_placed_ridden_left_and_taken_back() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    fill(&mut b, [-1, -1, -1], [12, -1, 1], "base:stone");
    fill(&mut b, [-1, 0, -1], [12, 2, 1], "base:air");
    fill(&mut b, [1, 0, 0], [10, 0, 0], "base:rail");
    let went = ride_once(&mut b, "cart", CART_KIND, [1.5, 0.1, 0.5]);
    assert!(went > 3.0, "{went}");
}
