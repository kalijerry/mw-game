//! 全网失电后的恢复和两张孤网的同期并网。规则只看传入的数，不认世界。
//!
//! 恢复次序：先用自启动机组给一个区送电，电厂要先吃到厂用电才能发电，
//! 再逐区合闸。合闸时冲击负荷超过在运出力的余量，就整网再停一次，不损坏设备。

/// 一个分区。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zone {
    /// 区内负荷。合闸瞬间按一倍半冲击。
    pub load: u64,
    /// 区内要厂用电才能启动的电厂出力。
    pub plant: u64,
    /// 启动这些电厂要的厂用电。
    pub service: u64,
    /// 区内自启动机组出力，没电也能起。
    pub black_start: u64,
    /// 已送电。
    pub live: bool,
}

/// 合闸结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    /// 这个区带电了。
    Live,
    /// 既没有带电的网也没有自启动机组，合了没反应。
    NoSource,
    /// 冲击超过余量，整网重新停电。
    Tripped,
}

/// 在运出力减去已带负荷。
pub fn spare(zones: &[Zone]) -> u64 {
    let (mut supply, mut load) = (0u64, 0u64);
    for z in zones.iter().filter(|z| z.live) {
        supply = supply.saturating_add(z.black_start).saturating_add(z.plant);
        load = load.saturating_add(z.load);
    }
    supply.saturating_sub(load)
}

/// 合上第 `i` 区的开关。带电网余量要够厂用电和一倍半的冲击负荷。
pub fn close(zones: &mut [Zone], i: usize) -> Close {
    let Some(z) = zones.get(i).copied() else {
        return Close::NoSource;
    };
    if z.live {
        return Close::Live;
    }
    let started = zones.iter().any(|z| z.live);
    if !started && z.black_start == 0 {
        return Close::NoSource;
    }
    let available = spare(zones).saturating_add(z.black_start);
    let surge = z.load.saturating_add(z.load / 2).saturating_add(z.service);
    if surge > available {
        for z in zones {
            z.live = false;
        }
        return Close::Tripped;
    }
    zones[i].live = true;
    Close::Live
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

    fn town() -> [Zone; 3] {
        let z = |load, plant, service, black_start| Zone {
            load,
            plant,
            service,
            black_start,
            live: false,
        };
        [z(10, 0, 0, 60), z(20, 200, 20, 0), z(100, 0, 0, 0)]
    }

    #[test]
    fn plant_first_then_loads() {
        let mut g = town();
        assert_eq!(close(&mut g, 1), Close::NoSource);
        for i in 0..3 {
            assert_eq!(close(&mut g, i), Close::Live, "第 {i} 区");
        }
    }

    #[test]
    fn wrong_order_trips_everything_without_damage() {
        let mut g = town();
        close(&mut g, 0);
        assert_eq!(close(&mut g, 2), Close::Tripped);
        assert!(g.iter().all(|z| !z.live));
        assert_eq!(close(&mut g, 0), Close::Live);
    }

    #[test]
    fn sync_waits_for_the_window() {
        assert!(!in_sync(1800, 10, 0));
        let at = next_sync(1800, 10, 0).unwrap();
        assert!(in_sync(1800, 10, at));
        assert_eq!(next_sync(0, 500, 0), None);
    }
}
