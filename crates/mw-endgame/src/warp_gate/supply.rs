//! 供货节拍和堆场：环上还缺哪种扇区件、下一件该备什么。只看环和门口在等的件数。

use super::ring::Ring;
use super::sector::{SectorKind, SECTOR_COUNT};
use super::Side;

/// 这一种段型在环上还空着几个位置；堆场最多收这么多件在等。
pub fn lacking(ring: &Ring, kind: SectorKind) -> u8 {
    let free = |p: &u8| SectorKind::at(*p) == kind && ring.grades[usize::from(*p)].is_none();
    (0..SECTOR_COUNT).filter(free).count() as u8
}

/// 下一件要备的扇区件：哪个方位、哪种段型。`waiting` 是门口已经在等的件数（按段型）。
/// 先承力段，再已经架得上的另外两段，最后是还在等承力段的；备齐了是 `None`。
pub fn next_needed(ring: &Ring, mut waiting: [u8; 3]) -> Option<(Side, SectorKind)> {
    let mut order: Vec<u8> = (0..SECTOR_COUNT)
        .filter(|&p| ring.grades[usize::from(p)].is_none())
        .collect();
    order.sort_by_key(|&p| match SectorKind::at(p) {
        SectorKind::Bearing => 0,
        _ if ring.is_passed(p - p % 3) => 1,
        _ => 2,
    });
    order.into_iter().find_map(|p| {
        let kind = SectorKind::at(p);
        let left = &mut waiting[kind as usize];
        if *left > 0 {
            *left -= 1;
            return None;
        }
        Some((Side::ALL[usize::from(p / 3)], kind))
    })
}
