//! 船和矿车按放的人面朝的方向摆。
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_play::vehicles::{BOAT_KIND, CART_KIND};

/// 把一个长方体逐格铺成 `block`。
fn fill(b: &mut Stepper, from: [i32; 3], to: [i32; 3], block: &str) {
    for x in from[0]..=to[0] {
        for y in from[1]..=to[1] {
            for z in from[2]..=to[2] {
                b.set([x, y, z], block).unwrap();
            }
        }
    }
}

/// 放下手里的 `item`，返回那一个载具朝哪（实体朝向，0 朝南，弧度）。
fn placed_yaw(b: &mut Stepper, item: &str, kind: &str, aim: [f32; 3]) -> f32 {
    b.hold(item, 1).unwrap();
    b.aim(aim);
    // 摆放朝向看服务端收到的视线，等转身先报上去。
    b.beats(20).unwrap();
    // 等的这会儿人在水里会浮沉，重新对准。
    b.aim(aim);
    b.click().unwrap();
    b.until("放下了", |b| {
        yaw_of(b, kind).is_some() && b.count(item) == 0
    })
    .unwrap();
    // 朝向随下一次快照到。
    b.beats(5).unwrap();
    yaw_of(b, kind).unwrap()
}

fn yaw_of(b: &Stepper, kind: &str) -> Option<f32> {
    let all = b.game.actor_instances(1.0);
    all.iter().find(|a| a.kind_name == kind).map(|a| a.yaw)
}

#[test]
fn a_boat_placed_looking_north_faces_north() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    fill(&mut b, [-2, -2, -5], [2, -2, 0], "base:stone");
    fill(&mut b, [-2, -1, -5], [2, -1, 0], "base:water");
    fill(&mut b, [-2, 0, -5], [2, 2, 0], "base:air");
    b.set([0, -1, 0], "base:stone").unwrap();
    let yaw = placed_yaw(&mut b, "boat", BOAT_KIND, [0.5, -0.1, -2.5]);
    assert!((yaw - std::f32::consts::PI).abs() < 0.05, "{yaw}");
}

#[test]
fn a_cart_placed_looking_east_faces_east() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    fill(&mut b, [-1, -1, -1], [6, -1, 1], "base:stone");
    fill(&mut b, [-1, 0, -1], [6, 2, 1], "base:air");
    fill(&mut b, [1, 0, 0], [5, 0, 0], "base:rail");
    let yaw = placed_yaw(&mut b, "cart", CART_KIND, [2.5, 0.1, 0.5]);
    assert!((yaw - std::f32::consts::FRAC_PI_2).abs() < 0.05, "{yaw}");
}
