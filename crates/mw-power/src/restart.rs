//! 全网失电后的恢复和两张孤网的同期并网。规则只看传入的数，不认世界。
//!
//! 恢复靠分区开关：缺电持续几秒就整网跳开，不损坏设备；之后从电源一侧起
//! 一个区一个区合闸，一次合得太多又会跳。

/// 电网连续缺电这么多个游戏秒，上面合着的分区开关一起跳开。
pub const TRIP_SECONDS: u8 = 5;

/// 一个合着的分区开关过了一秒：`short` 是它所在电网缺不缺电，`count` 是已连续缺了几秒。
/// 返回新的计数；`None` 表示这一秒该跳闸。跳闸不损坏设备。
pub fn trip_count(short: bool, count: u8) -> Option<u8> {
    match (short, count.saturating_add(1)) {
        (false, _) => Some(0),
        (true, n) if n < TRIP_SECONDS => Some(n),
        _ => None,
    }
}

/// 一圈相位。
pub const TURN: u64 = 3600;
/// 相差不超过这么多才允许合联络开关。
pub const SYNC_WINDOW: u64 = 100;

/// 两张孤网第 `second` 秒的相位差（0..[`TURN`]）。频差以每秒转过的相位计。
pub fn phase_gap(start: u64, slip_per_s: u64, second: u64) -> u64 {
    ((start % TURN) + (slip_per_s % TURN) * (second % TURN)) % TURN
}

/// 此刻合联络开关是否安全：相位差在窗口内，且频差不超过一个窗口每秒。
pub fn in_sync(start: u64, slip_per_s: u64, second: u64) -> bool {
    let gap = phase_gap(start, slip_per_s, second);
    slip_per_s <= SYNC_WINDOW && gap.min(TURN - gap) <= SYNC_WINDOW
}

/// 从 `second` 起最早能并网的时刻；做过一次同期操作后自动装置按它合闸。
/// 频差太大时没有。
pub fn next_sync(start: u64, slip_per_s: u64, second: u64) -> Option<u64> {
    (second..second.saturating_add(TURN)).find(|&s| in_sync(start, slip_per_s, s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lasting_shortage_trips() {
        let mut count = 0;
        for _ in 1..TRIP_SECONDS {
            count = trip_count(true, count).unwrap();
        }
        assert_eq!(trip_count(false, count), Some(0));
        assert_eq!(trip_count(true, count), None);
    }

    #[test]
    fn sync_waits_for_the_window() {
        assert!(!in_sync(1800, 10, 0));
        let at = next_sync(1800, 10, 0).unwrap();
        assert!(in_sync(1800, 10, at));
        assert_eq!(next_sync(0, 500, 0), None);
    }
}
