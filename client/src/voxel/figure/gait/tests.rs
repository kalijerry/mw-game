use super::*;

fn walk(walkers: &mut Walkers, speed: f32, mut p: Person) -> Pose {
    let mut pose = Pose::default();
    for _ in 0..90 {
        p.feet.x += f64::from(speed / 60.);
        pose = walkers.update(1. / 60., &[p])[0];
    }
    pose
}

#[test]
fn legs_swing_while_walking_and_close_when_standing() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    let mut widest = 0.0_f32;
    for _ in 0..120 {
        p.feet.x += f64::from(WALK / 60.);
        let pose = walkers.update(1. / 60., &[p])[0];
        assert!(pose.hip[0] * pose.hip[1] <= 1e-6, "两腿一前一后");
        widest = widest.max(pose.hip[0].abs());
    }
    assert!(widest > 0.45, "走动时迈步，最大 {widest}");
    let still = walk(&mut walkers, 0., p);
    assert!(still.hip[0].abs() < 0.01 && still.knee[0].abs() < 0.01);
}

#[test]
fn a_floor_that_carries_people_does_not_move_their_legs() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    p.pace = Some(0.);
    for _ in 0..60 {
        p.feet.x += 2. / 60.;
        let pose = walkers.update(1. / 60., &[p])[0];
        assert!(pose.hip[0].abs() < 0.01);
    }
}

#[test]
fn swimming_and_flying_fast_lay_the_body_down() {
    let base = Person::standing(1, Vec3::ZERO, 0.);
    let swim = Person {
        swimming: true,
        ..base
    };
    assert!(walk(&mut Walkers::default(), 2.5, swim).prone < -1.2);
    let fly = Person {
        flying: true,
        ..base
    };
    assert!(walk(&mut Walkers::default(), 20., fly).prone < -1.);
    assert!(walk(&mut Walkers::default(), 0., fly).prone.abs() < 0.01);
}

#[test]
fn head_turns_before_the_body_does() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    walkers.update(0.1, &[p]);
    p.yaw = 0.5;
    let pose = walkers.update(0.1, &[p])[0];
    assert_eq!(pose.yaw, 0.);
    assert!((pose.head[0] - 0.5).abs() < 1e-4);
    p.yaw = 2.;
    let pose = walkers.update(0.1, &[p])[0];
    assert!((turn(pose.yaw, p.yaw) - NECK).abs() < 1e-4);
}

#[test]
fn crawling_lays_the_body_on_the_ground_and_diving_stays_flat() {
    let base = Person::standing(1, Vec3::ZERO, 0.);
    let crawl = Person {
        prone: true,
        ..base
    };
    let pose = walk(&mut Walkers::default(), 1., crawl);
    assert!(pose.prone < -1.5 && pose.drop > 0.5);
    let dive = Person {
        prone: true,
        swimming: true,
        ..base
    };
    let pose = walk(&mut Walkers::default(), 0., dive);
    assert!(pose.prone < -1.2 && pose.drop.abs() < 0.01);
}

#[test]
fn hands_reach_up_a_ladder_and_move_while_climbing() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    p.climbing = true;
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for _ in 0..180 {
        p.feet.y += 2. / 60.;
        let pose = walkers.update(1. / 60., &[p])[0];
        low = low.min(pose.shoulder[0]);
        high = high.max(pose.shoulder[0]);
        assert_eq!(pose.prone, 0.);
    }
    assert!(high > 2.5 && low < 2., "{low} {high}");
}

#[test]
fn drawing_and_eating_move_the_arms() {
    let base = Person::standing(1, Vec3::ZERO, 0.);
    let still = walk(&mut Walkers::default(), 0., base);
    let draw = Person { draw: 1., ..base };
    let pose = walk(&mut Walkers::default(), 0., draw);
    assert!(pose.shoulder[1] > 1.4 && pose.elbow[0] > 2.);
    let eat = Person {
        eating: true,
        ..base
    };
    let pose = walk(&mut Walkers::default(), 0., eat);
    assert!(pose.elbow[1] > still.elbow[1] + 1.);
}

#[test]
fn keeping_the_local_walker_restarts_a_reused_peer_id() {
    let mut walkers = Walkers::default();
    let local = Person::standing(0, Vec3::ZERO, 0.);
    let peer = Person::standing(42, Vec3::ZERO, 0.);
    let people = [local, peer];
    walkers.update(0.1, &people);
    walkers.states.get_mut(&local.id).unwrap().phase = 1.;
    walkers.states.get_mut(&peer.id).unwrap().phase = 2.;
    let time = walkers.seconds;

    walkers.retain_player(local.id);
    assert_eq!(walkers.seconds, time);
    assert!(!walkers.states.contains_key(&peer.id));

    walkers.update(0.1, &people);
    assert_eq!(walkers.states[&local.id].phase, 1.);
    assert_eq!(walkers.states[&peer.id].phase, 0.);
}
