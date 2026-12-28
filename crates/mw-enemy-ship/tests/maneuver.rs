//! 追击、占位和后撤。

mod common;

use common::*;
use mw_enemy_ship::*;
use mw_gunnery::{Ammo, Breech};

fn battle(skill: Skill, style: Style, from: f64) -> Battle {
    Battle::new(
        captain(7, skill, style),
        Ship::new(1, [0.0, 0.0, 0.0], 0.0),
        Ship::new(2, [from, 0.0, 200.0], 180.0),
    )
}

#[test]
fn chases_a_runner() {
    let mut fight = battle(Skill::Regular, Style::Line, 900.0);
    fight.player.heading = 0.0;
    fight.player.speed = 4.5;
    fight.player_order = (Telegraph::Slow, 0.0);
    let start = fight.distance();
    fight.run(20);
    assert_eq!(fight.captain.memory.phase, Phase::Approach);
    fight.run(100);
    assert!(fight.distance() < start * 0.5, "{}", fight.distance());
}

#[test]
fn takes_up_a_broadside_at_its_favourite_range() {
    for (style, range) in [
        (Style::Charger, 110.0),
        (Style::Line, 220.0),
        (Style::Skirmisher, 340.0),
    ] {
        let mut fight = battle(Skill::Recruit, style, 600.0);
        fight.run(210);
        // 最后半分钟持续保距，不能只在一次转弯中碰巧路过。
        for _ in 0..30_000 / DECIDE_MS {
            fight.tick();
            assert_eq!(fight.captain.memory.phase, Phase::Engage, "{style:?}");
            let off = (fight.distance() - range).abs();
            assert!(off < range * 0.1, "{style:?} {}", fight.distance());
            let beam = fight.bearing().abs();
            assert!((75.0..105.0).contains(&beam), "{style:?} {beam}");
        }
    }
}

#[test]
fn skirmisher_opens_the_range_when_caught_up_close() {
    for skill in [Skill::Recruit, Skill::Regular, Skill::Veteran] {
        let mut fight = battle(skill, Style::Skirmisher, 168.0);
        fight.player.at[2] = 0.0;
        fight.enemy.heading = -90.0;
        fight.tick();
        assert!(fight.orders.rudder < 0.0);
        assert_eq!(fight.orders.telegraph, Telegraph::Full);
        fight.run(180);
        assert_eq!(fight.captain.memory.phase, Phase::Engage);
        assert!(
            (fight.distance() - 340.0).abs() < 15.0,
            "{skill:?} {}",
            fight.distance()
        );
    }
}

#[test]
fn avoids_a_head_on_pass_to_either_side_before_the_bows_meet() {
    for offset in [-12.0_f64, 12.0] {
        let mut fight = battle(Skill::Recruit, Style::Charger, 300.0);
        fight.player.at[2] = offset;
        fight.player_order = (Telegraph::Full, 0.0);
        fight.player.speed = 9.0;
        fight.enemy.speed = 9.0;
        fight.tick();
        assert_eq!(f64::from(fight.orders.rudder), -offset.signum());
        // 两艘长 101 格的船各留半条船长和舷宽余量。
        for _ in 0..30_000 / DECIDE_MS {
            fight.tick();
            assert!(fight.distance() > 103.0, "{offset} {}", fight.distance());
        }
        assert!(fight.enemy.at[0] > fight.player.at[0]);
    }
}

#[test]
fn veteran_crosses_a_moving_bow_from_either_side() {
    for direction in [-1.0, 1.0] {
        for skill in [Skill::Recruit, Skill::Veteran] {
            let mut fight = battle(skill, Style::Line, 220.0);
            fight.player.at[2] = 10.0 * direction;
            fight.player.heading = 90.0 * direction;
            fight.player.speed = 3.15;
            fight.player_order = (Telegraph::Slow, 0.0);
            fight.captain.memory.side = direction;
            fight.enemy.heading = -15.0 * direction;
            fight.enemy.speed = 5.85;
            fight.run(30);
            let ahead = (fight.enemy.at[2] - fight.player.at[2]) * direction;
            match skill {
                Skill::Veteran => {
                    assert!(ahead > 10.0, "{ahead}");
                    while fight.enemy.at[0] < fight.player.at[0] && fight.now_ms < 120_000 {
                        fight.tick();
                    }
                    assert!(
                        fight.enemy.at[0] >= fight.player.at[0],
                        "{:?} {:?}",
                        fight.enemy.at,
                        fight.player.at
                    );
                    assert!((fight.enemy.at[2] - fight.player.at[2]) * direction > 55.0);
                }
                _ => assert!(ahead < -100.0, "{ahead}"),
            }
        }
    }
}

#[test]
fn each_style_waits_for_repairs_before_rejoining() {
    for (style, limit) in [
        (Style::Skirmisher, 0.3),
        (Style::Line, 0.45),
        (Style::Charger, 0.6),
    ] {
        let mut fight = battle(Skill::Regular, style, 220.0);
        for (water, withdraw) in [
            (limit - 0.01, false),
            (limit, true),
            (limit - 0.10, true),
            (limit - 0.16, false),
        ] {
            fight.condition.flooding = water;
            fight.tick();
            assert_eq!(
                fight.captain.memory.phase == Phase::Withdraw,
                withdraw,
                "{style:?} {water}"
            );
        }
    }
}

#[test]
fn damaged_engines_limit_the_retreat_while_guns_keep_working() {
    let mut fight = battle(Skill::Regular, Style::Line, 220.0);
    fight.condition.flooding = 0.5;
    for (mobility, expected) in [
        (1.0, Telegraph::Full),
        (0.7, Telegraph::Half),
        (0.4, Telegraph::Slow),
        (0.0, Telegraph::Stop),
    ] {
        fight.condition.mobility = mobility;
        fight.tick();
        assert_eq!(fight.captain.memory.phase, Phase::Withdraw);
        assert_eq!(fight.orders.telegraph, expected);
    }
    fight.run(30);
    assert!(fight.shots > 0);
}

#[test]
fn the_last_chambered_round_keeps_an_empty_magazine_in_the_fight() {
    let mut fight = battle(Skill::Regular, Style::Line, 200.0);
    let mut gun = fight.gun_views()[0];
    gun.ap = 0;
    gun.he = 0;
    for breech in [
        Breech::Loading {
            ammo: Ammo::Ap,
            left: 1,
        },
        Breech::Loaded(Ammo::Ap),
        Breech::Empty,
    ] {
        gun.turret.breech = breech;
        let sight = fight.sight_at(fight.captain.due_ms(), std::slice::from_ref(&gun), &[]);
        let orders = fight.captain.decide(&sight).unwrap();
        if breech == Breech::Empty {
            assert_eq!(fight.captain.memory.phase, Phase::Withdraw);
            assert!(orders.guns.is_empty());
        } else {
            assert_eq!(fight.captain.memory.phase, Phase::Engage);
            assert!(orders
                .guns
                .iter()
                .any(|g| matches!(g, GunOrder::Aim { .. })));
        }
    }
}

#[test]
fn shows_the_sound_side_to_the_enemy() {
    for (port, starboard) in [(0.8, 0.0), (0.0, 0.8)] {
        let mut fight = battle(Skill::Recruit, Style::Line, 220.0);
        fight.condition.port = port;
        fight.condition.starboard = starboard;
        fight.run(90);
        // 左舷伤了就让对手待在右边，反之亦然。
        assert_eq!(fight.bearing() > 0.0, port > starboard);
    }
}

#[test]
fn withdraws_when_flooding_and_stops_when_sinking() {
    let mut fight = battle(Skill::Regular, Style::Line, 220.0);
    fight.run(60);
    let before = fight.distance();
    fight.condition.flooding = 0.6;
    fight.run(120);
    assert_eq!(fight.captain.memory.phase, Phase::Withdraw);
    assert_eq!(fight.orders.telegraph, Telegraph::Full);
    assert!(fight.distance() > before + 250.0, "{}", fight.distance());
    fight.condition.flooding = 0.9;
    fight.run(5);
    assert_eq!(fight.captain.memory.phase, Phase::Abandon);
    assert_eq!(fight.orders, Orders::default());
}
