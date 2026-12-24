//! 粗筛以后点到的和逐只核对的一样。
use crate::remote_life::RemoteActor;
use mw_scene::voxel::actors::raycast_actors;
use mw_world::environment::Environment;
use mw_world::Coord;

const KINDS: [&str; 4] = [
    "base:animal_dairy",
    "base:mob_wanderer",
    "base:boat",
    "base:shot_arrow",
];

#[test]
fn aiming_near_actors_only_finds_what_checking_all_of_them_finds() {
    let mut game = super::tests::remote();
    // 固定的伪随机数，每次跑都一样。
    let mut state = 7_u64;
    let mut roll = |n: i64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((state >> 33) as i64).rem_euclid(n)
    };
    let actors: Vec<_> = (0..400)
        .map(|id| RemoteActor {
            id,
            kind: KINDS[id as usize % KINDS.len()].into(),
            pos_mm: std::array::from_fn(|_| (roll(24_000) - 12_000) as Coord),
            vel_mm_s: std::array::from_fn(|_| (roll(40_000) - 20_000) as i32),
            yaw_mdeg: roll(360_000) as i32,
            hurt_seq: 0,
            down: false,
        })
        .collect();
    game.apply_remote_wildlife(1, 1, Environment::new(24_000).unwrap(), actors);
    let all = game.actor_instances(1.0);
    assert_eq!(all.len(), 400);
    let mut hits = 0;
    for _ in 0..2_000 {
        let eye: [f64; 3] = std::array::from_fn(|_| (roll(24_000) - 12_000) as f64 / 1e3);
        let dir: [f32; 3] = std::array::from_fn(|_| (roll(2_001) - 1_000) as f32 / 1e3);
        let reach = roll(9) as f32;
        let hit = game.hit_actor(eye, dir, reach);
        assert_eq!(hit, raycast_actors(eye, dir, reach, &all));
        hits += usize::from(hit.is_some());
    }
    assert!(hits > 200, "{hits}");
    for a in &all {
        assert_eq!(game.seen_actor(a.id).as_ref(), Some(a));
    }
}
