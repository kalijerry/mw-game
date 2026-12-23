//! 投射物规则：出手力度、抛物线与命中先后。

use mw_combat::projectile::*;

const AIR: fn([mw_coord::Coord; 3]) -> bool = |_| false;

#[test]
fn a_bow_needs_a_draw_and_a_crossbow_needs_loading() {
    let release_bow = |ms| release(Launcher::Bow, ArrowTier::Flint, ms);
    assert_eq!(release_bow(199), None);
    assert_eq!(release_bow(200), Some((16_000, 1)));
    assert_eq!(release_bow(1_000), Some((48_000, 4)));
    assert_eq!(release_bow(5_000), release_bow(1_000));
    assert_eq!(release(Launcher::Crossbow, ArrowTier::Steel, 1_249), None);
    assert_eq!(
        release(Launcher::Crossbow, ArrowTier::Steel, 1_250),
        Some((54_000, 9))
    );
}

/// 手算：水平 20 格/秒射出，1 秒后水平 20 格，下坠 sum(0.2·k·0.01, k=1..100) = 10.1 格。
#[test]
fn flight_is_a_parabola_whatever_the_step() {
    for step in [7, 50, 1_000] {
        let mut shot = Shot::new([0, 100_000, 0], [1, 0, 0], 20_000);
        let mut left = 1_000;
        while left > 0 {
            let dt = left.min(step);
            assert_eq!(shot.advance(dt, &AIR, &[]), None);
            left -= dt;
        }
        assert_eq!(shot.pos_mm, [20_000, 89_900, 0], "步长 {step}");
    }
}

#[test]
fn the_nearer_of_wall_and_target_is_hit() {
    let wall = |cell: [mw_coord::Coord; 3]| cell[0] == 5;
    let target = |x| ShotTarget {
        id: 7,
        min_mm: [x, 0, -300],
        max_mm: [x + 600, 2_000, 300],
    };
    let shoot = |t: ShotTarget| {
        let mut shot = Shot::new([0, 1_500, 0], [1, 0, 0], 48_000);
        shot.advance(1_000, &wall, &[t])
    };
    assert!(
        matches!(shoot(target(3_000)), Some(ShotEnd::Target { id: 7, at_mm }) if at_mm[0] == 3_000)
    );
    assert!(
        matches!(shoot(target(7_000)), Some(ShotEnd::Block { cell, at_mm }) if cell[0] == 5 && at_mm[0] < 5_000)
    );
}

#[test]
fn an_arrow_into_the_sky_eventually_vanishes() {
    let mut shot = Shot::new([0, 0, 0], [0, 1, 0], 48_000);
    assert_eq!(shot.advance(LIFETIME_MS, &AIR, &[]), None);
    assert_eq!(shot.advance(STEP_MS, &AIR, &[]), Some(ShotEnd::Expired));
}
