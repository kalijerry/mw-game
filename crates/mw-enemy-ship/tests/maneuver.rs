//! 追击、占位和后撤。

mod common;

use common::*;
use mw_enemy_ship::*;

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
        fight.run(240);
        assert_eq!(fight.captain.memory.phase, Phase::Engage, "{style:?}");
        let off = (fight.distance() - range).abs();
        assert!(off < range * 0.45, "{style:?} {}", fight.distance());
        let beam = fight.bearing().abs();
        assert!((45.0..135.0).contains(&beam), "{style:?} {beam}");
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
