//! 工地轨道与工装调度：没铺轨道时，吊机和冷源车只管自己那个方位；轨道连成一圈后，
//! 闲着的那台可以开到别的方位去干活，隔几个四分之一圈就多花几份行程时间。
//!
//! 一台工装同一时间只跟一个工位，跟上了就跟到这一步做完，不会中途被别处叫走。

use super::Side;

/// 轨道上走四分之一圈要多久，毫秒。
pub const TRAVEL_MS: u64 = 10_000;

/// 两个方位在轨道上隔几个四分之一圈。
pub fn quarters(a: Side, b: Side) -> u8 {
    let d = (a as u8).abs_diff(b as u8);
    d.min(4 - d)
}

/// 给空手的工位派工装。`homes` 是摆了这种工装的方位掩码，`holds` 是各工位手上那台的来处，
/// `want` 是哪些工位正需要这种工装。
pub(super) fn staff(homes: u8, rail: bool, want: [bool; 4], holds: &mut [Option<Side>; 4]) {
    // 原处的工装被拆走，或者轨道断了，手上的就没了。
    for (side, hold) in Side::ALL.into_iter().zip(holds.iter_mut()) {
        let kept = |from: &Side| homes & from.bit() != 0 && (rail || *from == side);
        *hold = hold.filter(|from| want[side as usize] && kept(from));
    }
    let mut free = homes;
    for from in holds.iter().flatten() {
        free &= !from.bit();
    }
    // 先各用各的，再借最近的。
    for side in Side::ALL {
        let i = side as usize;
        if want[i] && holds[i].is_none() && free & side.bit() != 0 {
            holds[i] = Some(side);
            free &= !side.bit();
        }
    }
    if !rail {
        return;
    }
    for side in Side::ALL {
        let i = side as usize;
        if !want[i] || holds[i].is_some() {
            continue;
        }
        let spare = Side::ALL.into_iter().filter(|f| free & f.bit() != 0);
        if let Some(from) = spare.min_by_key(|&f| quarters(f, side)) {
            holds[i] = Some(from);
            free &= !from.bit();
        }
    }
}
