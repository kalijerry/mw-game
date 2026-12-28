//! 落点修正、机动、一致性和远坐标。

mod common;

use common::*;
use mw_enemy_ship::*;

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
            log.push((fight.orders.telegraph, fight.orders.guns.len()));
        }
        (log, fight.shots, fight.hits)
    };
    let near = fight(0.0);
    assert_eq!(near, fight(0.0));
    let far = fight(1_000_000_000.0);
    assert_eq!(near, far);
    let edge = fight(99_000_000_000.0);
    assert!(edge.2 > 0, "远处打不中了：{edge:?}");
}

#[test]
fn deciding_early_does_nothing() {
    let mut fight = duel(1, Skill::Regular, 0.0);
    fight.tick();
    let due = fight.captain.due_ms();
    assert_eq!(due, DECIDE_MS);
    let guns = fight.gun_views();
    let sight = Sight {
        now_ms: due - 1,
        own: OwnShip {
            pose: fight.enemy.contact().pose,
            condition: fight.condition,
            guns: &guns,
        },
        target: None,
        falls: &[],
    };
    assert_eq!(fight.captain.decide(&sight), None);
}
