//! 踏上平移的甲板：先保留外层速度，再靠摩擦跟上；加减速超过静摩擦就打滑；离开时按惯性走。
mod scene;

use mw_physics::{MaterialDef, MaterialId, PhysicsRegistryBuilder};
use scene::{place, Scene, DT};

const PLAIN: &str = "base:plain";
const ICE: &str = "base:ice";

/// 甲板以每秒 10 格往 +x 走，外面一只不动的生物从正上方落下来。返回跟上甲板用了多久、滑了多远。
fn catch_up(material: &str) -> (f64, f64) {
    let mut s = Scene::flat(400, material);
    s.pose.velocity = [10.0, 0.0, 0.0];
    let mut who = scene::walker(1, [0.5, 1.4, 0.5], [0.0; 3]);
    let mut landed = None;
    for n in 1..4_000 {
        s.go([0.0; 3]);
        let moved = s.step(&mut who);
        let Some((_, at, _)) = s.crew.aboard(1) else {
            continue;
        };
        if s.crew.load(1) == Some(0.0) {
            assert!(who.place.velocity[0].abs() < 1e-9, "还没踩到就被带走了");
            continue;
        }
        let (first, from) = *landed.get_or_insert_with(|| {
            // 踩上后的第一步，外层速度最多变 μg·dt，绝不会一下变成 10。
            assert!(who.place.velocity[0] < 0.3, "{:?}", who.place.velocity);
            (n, at[0])
        });
        assert!(moved, "名册上的每步都要报位置");
        if (who.place.velocity[0] - 10.0).abs() < 1e-3 {
            return (f64::from(n - first) * DT, (at[0] - from).abs());
        }
    }
    panic!("一直没跟上");
}

#[test]
fn stepping_on_keeps_the_old_speed_and_friction_catches_up() {
    // μk·g：普通地面 0.75 × g，冰 0.09 × g。
    let g = mw_physics::DEFAULT_BASE_GRAVITY;
    let (plain_s, plain_far) = catch_up(PLAIN);
    let (ice_s, ice_far) = catch_up(ICE);
    let near = |got: f64, want: f64| (got - want).abs() < want * 0.05 + 0.1;
    assert!(near(plain_s, 10.0 / (0.75 * g)), "{plain_s}");
    assert!(near(ice_s, 10.0 / (0.09 * g)), "{ice_s}");
    assert!(near(plain_far, 100.0 / (2.0 * 0.75 * g)), "{plain_far}");
    assert!(near(ice_far, 100.0 / (2.0 * 0.09 * g)), "{ice_far}");
    assert!(ice_s > plain_s * 5.0 && ice_far > plain_far * 5.0);
}

/// 重力 10、静摩擦 0.5、动摩擦 0.3 的甲板往 +x 加速一秒，返回生物相对甲板的速度。
fn pushed(accel: f64) -> f64 {
    let grip = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    let mut b = PhysicsRegistryBuilder::with_defaults();
    let id = MaterialId("test:deck".into());
    b.register_material(id.clone(), grip, "test").unwrap();
    b.register_pair_override(mw_physics::MaterialPairOverride {
        pair: (MaterialId("base:player".into()), id),
        effective: grip,
        source_pack: "test".into(),
    })
    .unwrap();
    let mut s = Scene::flat(60, "test:deck");
    s.materials = b.freeze().unwrap();
    s.gravity = [0.0, -10.0, 0.0];
    let mut who = scene::walker(1, [0.5, 1.01, 0.5], [0.0; 3]);
    for _ in 0..120 {
        s.go([0.0; 3]);
        s.step(&mut who);
    }
    assert!(s.crew.load(1).unwrap() > 9.0);
    for _ in 0..120 {
        s.go([accel, 0.0, 0.0]);
        s.step(&mut who);
    }
    who.place.velocity[0] - s.pose.velocity[0]
}

#[test]
fn a_hard_push_slips_and_a_gentle_one_holds() {
    assert!(pushed(4.0).abs() < 2e-3, "{}", pushed(4.0));
    // 跟不上的部分：(8 - 0.3 × 10) × 1 秒。
    assert!((pushed(8.0) + 5.0).abs() < 0.05, "{}", pushed(8.0));
}

#[test]
fn leaving_the_deck_keeps_its_speed_until_the_ground_stops_it() {
    let mut s = Scene::flat(3, PLAIN);
    s.ground = Some(-6);
    let mut who = scene::walker(1, [0.5, 1.01, 0.5], [0.0; 3]);
    for _ in 0..60 {
        s.go([0.0; 3]);
        s.step(&mut who);
    }
    for _ in 0..240 {
        s.go([4.0, 0.0, 0.0]);
        s.step(&mut who);
    }
    assert!((who.place.velocity[0] - 8.0).abs() < 1e-2);
    // 甲板忽然没了：水平速度不变，落地后滑一段停下交还。
    let flying = who.place;
    s.decks_gone = true;
    let mut released = false;
    let mut fell = 0.0f64;
    for _ in 0..1_200 {
        s.step(&mut who);
        if who.place.at[1] > -4.9 {
            fell = fell.max(who.place.at[0] - flying.at[0]);
            assert!((who.place.velocity[0] - 8.0).abs() < 1e-2, "空中不该减速");
        }
        if !s.crew.holds(1) {
            released = true;
            break;
        }
    }
    assert!(released && fell > 4.0, "{released} {fell}");
    assert!((who.place.at[1] + 5.0).abs() < 0.02, "{:?}", who.place.at);
    assert!(who.place.velocity[0].abs() < 0.06);
}

#[test]
fn entering_and_leaving_changes_the_speed_once() {
    let mut s = Scene::flat(6, PLAIN);
    s.pose.velocity = [3.0, 0.5, -7.0];
    s.pose.spin = [0.0, 0.4, 0.0];
    let deck = place(&s.pose);
    let outer = mw_space::Mover {
        at: [4.2, 1.7, -3.1],
        velocity: [1.0, -2.0, 0.3],
    };
    let back = deck.leave(deck.enter(outer));
    for a in 0..3 {
        assert!((back.velocity[a] - outer.velocity[a]).abs() <= 1e-5);
        assert!((back.at[a] - outer.at[a]).abs() <= 1e-5);
    }
}

#[test]
fn it_strolls_on_a_moving_deck_without_walking_off() {
    let mut s = Scene::flat(5, PLAIN);
    s.pose.velocity = [6.0, 0.0, 2.0];
    let mut who = scene::walker(3, [0.5, 1.01, 0.5], [6.0, 0.0, 2.0]);
    who.speed_mm_s = 1_000;
    let mut far = 0.0f64;
    for _ in 0..120 * 120 {
        s.go([0.0; 3]);
        s.step(&mut who);
        let (_, at, _) = s.crew.aboard(3).expect("一直在车上");
        assert!(at[0].abs() < 5.9 && at[2].abs() < 5.9, "{at:?}");
        far = far.max(at[0].hypot(at[2]));
    }
    assert!(far > 1.5, "两分钟里没怎么走动：{far}");
}

#[test]
fn long_and_short_steps_agree() {
    let run = |steps: u32| {
        let mut s = Scene::flat(60, PLAIN);
        s.steps = steps;
        s.pose.velocity = [5.0, 0.0, 0.0];
        let mut who = scene::walker(1, [0.5, 1.01, 0.5], [0.0; 3]);
        for _ in 0..240 / steps {
            s.go([2.0, 0.0, 0.0]);
            s.step(&mut who);
        }
        who.place
    };
    let (a, b) = (run(1), run(6));
    // 踏上去的那一步由宿主推进，步子长的晚 5 个物理步起步，位置差不超过这段路。
    assert!((a.at[0] - b.at[0]).abs() < 0.3, "{a:?} {b:?}");
    assert!((a.velocity[0] - b.velocity[0]).abs() < 0.02, "{a:?} {b:?}");
}
