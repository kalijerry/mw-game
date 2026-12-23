//! 甲板上骑乘坐骑和船：转向、前进、冲出甲板保持动量、权威端同步局部位置。
mod scene;

use mw_passengers::{rideable_on_deck, Passengers, Stage};
use mw_space_store::SpaceKey;
use mw_transport::{BOAT_KIND, CART_KIND, MOUNT_KIND};
use scene::{place, Plate, Scene};

#[test]
fn only_boats_and_mounts_are_rideable_on_deck() {
    assert!(rideable_on_deck(BOAT_KIND));
    assert!(rideable_on_deck(MOUNT_KIND));
    assert!(!rideable_on_deck(CART_KIND));
    assert!(!rideable_on_deck("base:wanderer"));
}

#[test]
fn steering_moves_a_deck_rider_and_keeps_momentum_off_the_edge() {
    let mut s = Scene::flat(4, "base:plain");
    s.ground = Some(-6);
    s.pose.velocity = [4.0, 0.0, 0.0];
    let mut who = scene::walker(1, [0.5, 1.01, 0.5], [4.0, 0.0, 0.0]);
    for _ in 0..30 {
        s.go([0.0; 3]);
        s.step(&mut who);
    }
    let (_, start, _) = s.crew.aboard(1).expect("在甲板上");
    assert!(s.crew.set_steer(1, Some(([0.0, 5.0], 0))));
    for _ in 0..360 {
        s.go([0.0; 3]);
        s.step(&mut who);
        if s.crew.aboard(1).is_none() {
            break;
        }
    }
    assert!(
        s.crew.aboard(1).is_none(),
        "应从 +z 边缘驶离甲板，起点 {start:?}，当前 {:?}",
        s.crew.aboard(1)
    );
    assert!(
        who.place.velocity[0] > 3.5,
        "保留甲板 x 速度：{:?}",
        who.place
    );
    assert!(
        who.place.velocity[2] > 2.0,
        "保留驶离 z 速度：{:?}",
        who.place
    );
}

#[test]
fn set_aboard_pose_updates_local_spot_for_the_matching_space_only() {
    let mut s = Scene::flat(6, "base:plain");
    let mut who = scene::walker(1, [0.5, 1.01, 0.5], [0.0; 3]);
    s.step(&mut who);
    assert!(!s
        .crew
        .set_aboard_pose(1, SpaceKey(99), [2.0, 1.01, 2.0], 90_000));
    assert!(s
        .crew
        .set_aboard_pose(1, SpaceKey(1), [2.0, 1.01, 2.0], 90_000));
    let (space, at, yaw) = s.crew.aboard(1).expect("仍在甲板上");
    assert_eq!(space, SpaceKey(1));
    assert!((at[0] - 2.0).abs() < 1e-6 && (at[2] - 2.0).abs() < 1e-6);
    assert_eq!(yaw, 90_000);
    // 再推一步也不会被当成传送甩出名册。
    s.step(&mut who);
    let (_, after, _) = s.crew.aboard(1).expect("步进后仍在甲板上");
    assert!((after[0] - 2.0).abs() < 0.05 && (after[2] - 2.0).abs() < 0.05);
}

#[test]
fn clearing_steer_stops_a_rider_from_drifting() {
    let mut crew = Passengers::new(1);
    assert!(!crew.set_steer(42, Some(([1.0, 0.0], 0))));
    let mut s = Scene::flat(10, "base:plain");
    let mut who = scene::walker(1, [0.5, 1.01, 0.5], [0.0; 3]);
    let world = Plate {
        half: 100,
        top: -100,
        material: "base:plain".into(),
    };
    let deck = mw_passengers::Deck {
        key: SpaceKey(1),
        view: &s.plate,
        placed: place(&s.pose),
        reach: ([-12.0, -2.0, -12.0], [12.0, 6.0, 12.0]),
        gravity: s.gravity,
    };
    let stage = Stage {
        decks: &[deck],
        world: &world,
        materials: &s.materials,
        gravity: s.gravity,
        now_ms: 10,
        steps: 1,
    };
    crew.step(&stage, &[who]);
    assert!(crew.set_steer(1, Some(([0.0, 3.0], 0))));
    assert!(crew.set_steer(1, None));
    s.crew = crew;
    for _ in 0..30 {
        s.step(&mut who);
    }
    let (_, at, _) = s.crew.aboard(1).expect("仍在甲板上");
    assert!((at[2] - 0.5).abs() < 0.05, "{at:?}");
}
