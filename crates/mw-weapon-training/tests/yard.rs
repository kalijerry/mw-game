//! 逐格核对同靶位的装配、观察与出口，独立于六步演练中的库存预期。

use mw_weapon_training::{
    assembly::Layout,
    drill::{trial, Obstacle, QUAY, SHIP, TANK},
    mount::{Heading, Pose},
    Outcome::{Blocked, Fired, Forbidden, LostSight, Skipped},
    Reject,
};

#[test]
fn the_same_wall_can_block_either_side() {
    // 靶在 (12, 1, -16)，四分之一处为 (3, 1, -4)。
    // 岸座左口和横摇后的船右口都在原点上方一格。炮手从高处仍能点名。
    let wall = Blocked([3, 1, -4]);
    let trials = [
        (QUAY, [wall, Fired], [Forbidden, Fired]),
        (TANK, [Fired, Fired], [Fired, Fired]),
        (SHIP, [Fired, wall], [Fired, Forbidden]),
    ];
    for (pose, blocked, restricted) in trials {
        let shot = trial(Layout::Twin, pose, Obstacle::Wall).unwrap();
        assert_eq!(shot.confirmation, Some(Ok(blocked)));
        assert_eq!(shot.ledger.flipped, if pose == TANK { 2 } else { 1 });
        let train = trial(Layout::Twin, pose, Obstacle::Train).unwrap();
        assert_eq!(train.confirmation, Some(Ok(restricted)));
        assert_eq!(train.ledger, shot.ledger);
    }
}

#[test]
fn single_outlets_and_twin_rigs_share_the_same_ledger() {
    for layout in [Layout::Handheld, Layout::Wall, Layout::Long, Layout::Twin] {
        for pose in [QUAY, TANK, SHIP] {
            let second = if layout == Layout::Twin {
                LostSight
            } else {
                Skipped
            };
            let blind = trial(layout, pose, Obstacle::Island).unwrap();
            assert_eq!(blind.confirmation, Some(Ok([LostSight, second])));
            assert_eq!(blind.ledger.fired, 0);
            let clear = trial(layout, pose, Obstacle::Clear).unwrap();
            assert_eq!(clear.ledger.fired, 1 + u32::from(layout == Layout::Twin));
            let wall = trial(layout, pose, Obstacle::Wall).unwrap();
            for sample in [blind, clear, wall] {
                let l = sample.ledger;
                assert_eq!(l.left + l.right + l.chest + l.fired, 8);
                assert_eq!(l.flipped, l.fired);
                assert_eq!(l.flying, 0);
            }
        }
    }
    let hand = trial(Layout::Handheld, QUAY, Obstacle::Wall).unwrap();
    assert_eq!(hand.confirmation, Some(Ok([Fired, Skipped])));
    for layout in [Layout::Wall, Layout::Long] {
        let low = trial(layout, QUAY, Obstacle::Wall).unwrap();
        assert_eq!(low.confirmation, Some(Ok([Blocked([3, 1, -4]), Skipped])));
    }
}

#[test]
fn invalid_pose_cannot_be_silently_replaced_with_the_default() {
    let bad = Pose::Ship {
        origin: [0; 3],
        heading: Heading::North,
        roll: 2,
    };
    assert_eq!(
        trial(Layout::Twin, bad, Obstacle::Clear),
        Err(Reject::InvalidSetup)
    );
}
