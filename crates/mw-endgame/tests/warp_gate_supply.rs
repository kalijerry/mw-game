//! 供货节拍：下一件缺什么，堆场还收几件。

use mw_endgame::warp_gate::ring::Ring;
use mw_endgame::warp_gate::sector::{Grade, SectorKind};
use mw_endgame::warp_gate::supply::{lacking, next_needed};
use mw_endgame::warp_gate::Side;

#[test]
fn bearings_come_first_and_waiting_parts_are_counted_off() {
    let ring = Ring::default();
    let first = next_needed(&ring, [0, 0, 0]);
    assert_eq!(first, Some((Side::North, SectorKind::Bearing)));
    let third = next_needed(&ring, [2, 0, 0]);
    assert_eq!(third, Some((Side::South, SectorKind::Bearing)));
    // 四个承力段都在门口了，接着备北面的供能段。
    let after = next_needed(&ring, [4, 0, 0]);
    assert_eq!(after, Some((Side::North, SectorKind::Power)));
    assert_eq!(next_needed(&ring, [4, 4, 4]), None);
}

#[test]
fn a_tested_bearing_moves_its_side_to_the_front() {
    let mut ring = Ring::default();
    for pos in [0, 3, 6, 9] {
        ring.grades[pos] = Some(Grade::High);
    }
    ring.passed = 1 << 6;
    assert_eq!(lacking(&ring, SectorKind::Bearing), 0);
    assert_eq!(lacking(&ring, SectorKind::Power), 4);
    let next = next_needed(&ring, [0, 0, 0]);
    assert_eq!(next, Some((Side::South, SectorKind::Power)));
}
