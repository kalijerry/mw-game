//! 潮汐港，独立按初始库存和逐次输入核对演练。

use mw_weapon_training::{
    drill::{replay, Disconnect, Route, Step},
    Outcome, Policy, Reject, Side, FLIGHT_TICKS,
};

fn counts(step: &Step) -> [u32; 4] {
    let l = step.ledger;
    [l.left, l.right, l.chest, l.fired]
}

#[test]
fn eight_rounds_six_steps() {
    let steps = replay(Route::default()).unwrap();
    assert_eq!(
        steps.each_ref().map(counts),
        [
            [3, 2, 2, 1],
            [3, 1, 2, 2],
            [3, 1, 2, 2],
            [3, 0, 2, 3],
            [2, 1, 1, 4],
            [2, 1, 1, 4],
        ]
    );
    let [clear, wall, island, rail, outage, reconnect] = steps;
    assert_eq!(clear.probe, Some(Err(Reject::Unauthorized)));
    assert_eq!(clear.impacts[0].side, Side::Right);
    assert!(clear.impacts[0].flipped);
    assert_eq!(
        wall.confirmation,
        Some(Ok([Outcome::Blocked([3, 1, -4]), Outcome::Fired]))
    );
    assert!(!wall.impacts[0].flipped);
    assert_eq!(island.confirmation, Some(Ok([Outcome::LostSight; 2])));
    assert_eq!(
        rail.confirmation,
        Some(Ok([Outcome::Forbidden, Outcome::Fired]))
    );
    assert_eq!(rail.probe, Some(Err(Reject::Unauthorized)));
    assert_eq!(rail.impacts.len(), 1);
    assert_eq!(rail.impacts[0].request, 6);
    assert_eq!(outage.impacts[0].side, Side::Left);
    assert_ne!(rail.impacts[0].gunner, outage.impacts[0].gunner);
    assert_eq!(reconnect.confirmation, None);
    assert_eq!(reconnect.ledger.flipped, 3);
}

#[test]
fn eight_routes_conserve_every_round_and_replay_identically() {
    for wall in [Policy::Ready, Policy::Together] {
        for disconnect in [Disconnect::After, Disconnect::Before] {
            for manual in [true, false] {
                let route = Route {
                    wall,
                    disconnect,
                    manual,
                };
                let steps = replay(route).unwrap();
                assert_eq!(steps, replay(route).unwrap());
                let first = u32::from(wall == Policy::Ready);
                let train = u32::from(disconnect == Disconnect::After);
                let hand = u32::from(manual);
                let mut total = 0;
                for (i, step) in steps.iter().enumerate() {
                    assert_eq!(counts(step).iter().sum::<u32>(), 8);
                    assert!(step.impacts.iter().all(|p| p.at == step.at + FLIGHT_TICKS));
                    total += step.impacts.len() as u32;
                    assert_eq!(step.ledger.fired, total);
                    assert_eq!(step.ledger.flying, 0);
                    println!(
                        "港口 {first}{train}{hand} {i} {} {:?} {} {:?}",
                        step.at,
                        counts(step),
                        step.ledger.flipped,
                        step.confirmation
                    );
                }
                // 首发总是右口，墙前可多打一发。列车一发若已提交，才有空膛可从箱里补回。
                assert_eq!(steps[1].ledger.right, 2 - first);
                assert_eq!(steps[2].ledger, steps[1].ledger);
                assert_eq!(steps[3].ledger.right, 2 - first - train);
                assert_eq!(steps[3].probe, Some(Err(Reject::Unauthorized)));
                assert_eq!(steps[4].ledger, steps[5].ledger);
                assert_eq!(
                    counts(&steps[5]),
                    [3 - hand, 2 - first, 2 - train, 1 + first + train + hand]
                );
                assert_eq!(steps[5].ledger.flipped, 1 + train + hand);
            }
        }
    }
}
