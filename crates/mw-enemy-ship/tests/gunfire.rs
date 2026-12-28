//! 落点修正、机动、一致性和远坐标。

mod common;

use common::*;
use mw_coord::{Coord, HORIZONTAL_LIMIT};
use mw_enemy_ship::*;
use mw_gunnery::{
    direction, Ammo, Caliber, Flight, Mount, Part, PartKind, TurretId, WorldPoint, STEP_HZ,
};

fn duel(seed: u64, skill: Skill, at: f64) -> Battle {
    Battle::new(
        captain(seed, skill, Style::Line),
        Ship::new(1, [at, 0.0, -at], -90.0),
        Ship::new(2, [at + 230.0, 0.0, -at], -90.0),
    )
}

/// 对手停着时，十六局合起来：开头 30 秒和之后 90 秒的命中率。
fn hit_rates(skill: Skill) -> [f64; 2] {
    let mut tally = [[0; 2]; 2];
    for seed in 0..16 {
        let mut fight = duel(seed, skill, 0.0);
        for (tally, seconds) in tally.iter_mut().zip([30, 90]) {
            let (shots, hits) = (fight.shots, fight.hits);
            fight.run(seconds);
            tally[0] += fight.shots - shots;
            tally[1] += fight.hits - hits;
        }
    }
    let rates = tally.map(|[shots, hits]| f64::from(hits) / f64::from(shots));
    println!("{skill:?} {rates:?} {tally:?}");
    rates
}

#[test]
fn corrects_fire_onto_a_still_target() {
    let [early, late] = hit_rates(Skill::Veteran);
    assert!(late > 0.5 && late > early, "{early} {late}");
    let [_, recruit] = hit_rates(Skill::Recruit);
    assert!(recruit < late, "{recruit} {late}");
}

#[test]
fn hard_zigzags_spoil_the_aim() {
    let run = |weave: bool| {
        let (mut shots, mut hits) = (0, 0);
        for seed in 0..16 {
            let mut fight = duel(seed, Skill::Veteran, 0.0);
            fight.player.speed = 5.85;
            for leg in 0..12 {
                let rudder = match (weave, leg % 2) {
                    (false, _) => 0.0,
                    (true, 0) => 1.0,
                    (true, _) => -1.0,
                };
                fight.player_order = (Telegraph::Half, rudder);
                fight.run(10);
            }
            shots += fight.shots;
            hits += fight.hits;
        }
        println!("蛇形={weave} {hits}/{shots}");
        f64::from(hits) / f64::from(shots)
    };
    let (straight, zigzag) = (run(false), run(true));
    assert!(zigzag < straight * 0.75, "{straight} {zigzag}");
}

#[test]
fn same_inputs_same_fight_and_far_away_too() {
    let fight = |at: f64| {
        let mut fight = duel(3, Skill::Veteran, at);
        let mut log = Vec::new();
        for _ in 0..120 {
            fight.tick();
            log.push((
                fight.orders.telegraph,
                fight.orders.guns.len(),
                fight.captain.memory.phase,
                fight.shots,
                fight.hits,
            ));
        }
        (log, fight.shots, fight.hits)
    };
    let near = fight(0.0);
    assert_eq!(near, fight(0.0));
    let far = fight(1_000_000_000.0);
    assert_eq!(near, far);
    let edge = fight(99_000_000_000.0);
    assert!(edge.2 > 0, "远处打不中了：{edge:?}");
    assert_eq!(near, edge);
    for at in [HORIZONTAL_LIMIT - 1024, -HORIZONTAL_LIMIT + 1024] {
        assert_eq!(near, fight(at as f64));
    }
}

#[test]
fn translating_a_sighting_to_the_world_limit_preserves_every_order_and_correction() {
    // 两船原点保留可精确表示的小数。转过的炮座、瞄准点和落点另有格内偏移。
    let decide = |origin: Coord| {
        let at = origin as f64;
        let mut fight = duel(5, Skill::Veteran, at);
        fight.enemy.heading = -77.0;
        fight.enemy.at = [at + 0.25, 0.0, -at - 0.125];
        fight.player.heading = 31.0;
        fight.player.speed = 4.5;
        let views = fight.gun_views();
        let mut sight = fight.sight_at(0, &views, &[]);
        let first = fight.captain.decide(&sight).unwrap();
        let falls = [Fall {
            at: WorldPoint::new([origin + 204, 0, -origin + 7], [0.17, 0.0, 0.27]),
            hit: false,
        }];
        sight.now_ms = DECIDE_MS;
        sight.falls = &falls;
        let next = fight.captain.decide(&sight).unwrap();
        assert!(next.guns.iter().any(|g| matches!(g, GunOrder::Aim { .. })));
        assert_ne!(fight.captain.memory.correction, [0.0; 2]);
        (first, next, fight.captain.memory)
    };
    let near = decide(0);
    for at in [HORIZONTAL_LIMIT - 512, -HORIZONTAL_LIMIT + 512] {
        assert_eq!(near, decide(at));
    }
}

#[test]
fn a_short_or_long_splash_changes_the_next_aim_in_the_opposite_direction() {
    let fight = duel(2, Skill::Veteran, 0.0);
    let views = fight.gun_views();
    let mut sight = fight.sight_at(0, &views, &[]);
    let mut captain = fight.captain;
    let aim = |orders: Orders| {
        orders
            .guns
            .into_iter()
            .find_map(|order| match order {
                GunOrder::Aim {
                    turret: TurretId(0),
                    yaw,
                    pitch,
                } => Some((yaw, pitch)),
                _ => None,
            })
            .unwrap()
    };
    let (yaw, pitch) = aim(captain.decide(&sight).unwrap());
    sight.now_ms = DECIDE_MS;
    // 第一门炮在目标左后方。两次落点分别短且偏左、长且偏右。
    for (cell, sign) in [([190, 0, -30], 1), ([310, 0, 35], -1)] {
        let mut observed = captain.clone();
        let mut fall = [Fall {
            at: WorldPoint::new(cell, [0.0; 3]),
            hit: false,
        }];
        let (new_yaw, new_pitch) = aim(observed
            .decide(&Sight {
                falls: &fall,
                ..sight
            })
            .unwrap());
        assert!((new_pitch - pitch) * sign > 0);
        assert!((new_yaw - yaw) * sign > 0);
        fall[0].hit = true;
        let hit = captain
            .clone()
            .decide(&Sight {
                falls: &fall,
                ..sight
            })
            .unwrap();
        assert_eq!(aim(hit), (yaw, pitch));
    }
}

#[test]
fn a_course_change_discounts_the_previous_correction_once() {
    let mut fight = duel(3, Skill::Veteran, 0.0);
    let guns = fight.gun_views();
    fight
        .captain
        .decide(&fight.sight_at(0, &guns, &[]))
        .unwrap();
    let mut corrected = fight.captain.clone();
    corrected.memory.correction = [1000.0, -500.0];
    // 两位同种子的舰长经历相同的机动，抵消重新估计目标时的随机偏差。
    for (step, speed, retained, jinks) in [(1, 1.0, 1.0, 0), (2, 5.0, 0.6, 1), (3, 5.0, 0.6, 1)] {
        fight.player.speed = speed;
        let sight = fight.sight_at(step * DECIDE_MS, &guns, &[]);
        fight.captain.decide(&sight).unwrap();
        corrected.decide(&sight).unwrap();
        assert_eq!(corrected.memory.jinks, jinks);
        for (axis, initial) in [1000.0, -500.0].into_iter().enumerate() {
            let delta = corrected.memory.correction[axis] - fight.captain.memory.correction[axis];
            assert!((delta - retained * initial).abs() < 1e-9);
        }
    }
}

#[test]
fn both_calibers_land_at_the_selected_height_with_short_and_long_barrels() {
    let mut fight = duel(8, Skill::Veteran, 0.0);
    let mut gun = fight.gun_views()[0];
    // 去掉初见目标的测距误差，保留每发固有散布。炮口与靶心都在 z = 0.5。
    fight.captain.memory.phase = Phase::Engage;
    for caliber in [Caliber::Light, Caliber::Heavy] {
        let spec = caliber.spec();
        for length in [spec.min_barrel, spec.max_barrel] {
            let part = |kind, cell| Part {
                kind,
                caliber,
                cell,
            };
            let mut parts = vec![
                part(PartKind::Ring, [0, 5, 0]),
                part(PartKind::Loader, [0, 4, 0]),
            ];
            parts.extend((1..=length).map(|n| part(PartKind::Barrel, [n as i32, 6, 0])));
            let mount = Mount::assemble(&parts).unwrap();
            gun.turret.mount = mount;
            for (range, ammo, height) in [(160.0, Ammo::Ap, 0.1), (420.0, Ammo::He, 1.6)] {
                fight.player.at[0] = range;
                let sight = fight.sight_at(fight.captain.due_ms(), std::slice::from_ref(&gun), &[]);
                let orders = fight.captain.decide(&sight).unwrap();
                assert!(orders.guns.contains(&GunOrder::Load(gun.id, ammo)));
                let GunOrder::Aim { yaw, pitch, .. } = orders.guns[0] else {
                    panic!("未给出瞄准角");
                };
                // 用舰炮的逐步弹道独立验算，按两个物理步之间的交点量偏差。
                let dir = direction(yaw, pitch);
                let mut flight = Flight {
                    at: WorldPoint::new([0; 3], mount.pivot())
                        .moved(dir.map(|v| v * mount.reach())),
                    velocity: dir.map(|v| v * mount.muzzle_speed()),
                };
                let mut rise = None;
                for _ in 0..20 * STEP_HZ {
                    let [x, y, _] = flight.at.from_origin([0.5, 0.0, 0.5]);
                    let [dx, dy, _] = flight.step(spec.drag);
                    if x + dx >= range {
                        rise = Some(y + (range - x) / dx * dy);
                        break;
                    }
                }
                // 老手散布上限 0.25°，计入飞行时间随仰角的变化。
                assert!(
                    (rise.unwrap() - height).abs() < range * 0.005,
                    "{caliber:?} {length} {range} {rise:?}"
                );
            }
        }
    }
}

#[test]
fn deciding_early_does_nothing() {
    let mut fight = duel(1, Skill::Regular, 0.0);
    fight.tick();
    let due = fight.captain.due_ms();
    assert_eq!(due, DECIDE_MS);
    let guns = fight.gun_views();
    let sight = Sight {
        target: None,
        ..fight.sight_at(due - 1, &guns, &[])
    };
    let before = fight.captain.clone();
    assert_eq!(fight.captain.decide(&sight), None);
    assert_eq!(fight.captain, before);
}
