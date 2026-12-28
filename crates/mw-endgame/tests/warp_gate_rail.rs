//! 工地轨道：一台工装挪着管几个方位。

use mw_endgame::warp_gate::rail::TRAVEL_MS;
use mw_endgame::warp_gate::sector::{Grade, Sector, SectorKind};
use mw_endgame::warp_gate::{Aids, Side, WarpGateBlocked, WarpGateState, WARP_POWER_TIER};

fn bearing() -> Sector {
    Sector::loose(SectorKind::Bearing, Grade::High)
}

/// 每次最多走七秒，一直走到 `end` 或没有可走的步。
fn run(gate: &mut WarpGateState, from: u64, end: u64) {
    let mut at = from;
    while at < end && gate.next_change_ms(true, false).is_some() {
        let dt = 7_000.min(end - at);
        let mut left = dt;
        while left > 0 && gate.next_change_ms(true, false).is_some() {
            left = gate.advance(at + dt - left, left, true, false);
        }
        at += dt;
    }
}

/// 没有轨道时一台吊机只管自己那一侧；轨道连通后它能开过去，多花行程时间。
#[test]
fn on_rails_one_crane_and_one_chiller_serve_every_side_in_turn() {
    let one = Aids {
        cranes: Side::North.bit(),
        chillers: Side::North.bit(),
        surge: false,
        rail: false,
    };
    let mut gate = WarpGateState::new();
    gate.set_aids(one);
    gate.place(bearing()).unwrap();
    gate.place(bearing()).unwrap();
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, true),
        Some(WarpGateBlocked::NoCrane(Side::East))
    );
    gate.set_aids(Aids { rail: true, ..one });
    // 只有一台：北边的用着，东边的等它空出来。
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, true),
        Some(WarpGateBlocked::NoCrane(Side::East))
    );
    run(&mut gate, 0, 30_000);
    assert!(gate.ring().berths[0].unwrap().testing);
    let east = gate.ring().berths[1].unwrap();
    assert_eq!((east.tool, east.away), (Some(Side::North), 1));
    assert_eq!(east.duration(), 30_000 + TRAVEL_MS);
    run(&mut gate, 30_000, 120_000);
    assert_eq!(gate.ring().passed.count_ones(), 2);
}

/// 开工以后别的工位开出来，也不会把正在用的工装叫走。
#[test]
fn a_busy_tool_is_not_called_away() {
    let mut gate = WarpGateState::new();
    gate.set_aids(Aids {
        cranes: Side::East.bit(),
        chillers: 0,
        surge: false,
        rail: true,
    });
    gate.place(bearing()).unwrap();
    let first = gate.ring().berths.iter().flatten().next().copied().unwrap();
    gate.place(bearing()).unwrap();
    let still = gate.ring().berths[usize::from(first.pos / 3)].unwrap();
    assert_eq!(still.tool, Some(Side::East));
}
