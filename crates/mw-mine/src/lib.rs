//! 矿井的分层规则：越深越慢，缺通风或排水就限产，不塌方也不伤人。纯整数，不读世界。
//!
//! 采石机正下方每层 [`LAYER`] 格。第 [`VENT_FROM`] 层起是深部，要扇风机；
//! 第 [`DRAIN_FROM`] 层起还要水泵。深部每往下八层提升要多花时间，装了提升机就没有这一项。
//! 提升机旁再配井下破碎机，碎矿装得满箕斗，深部还能快四分之一；没有提升机时它不起作用。
//! 深部不回填时按房柱法开采，留下矿柱（见 [`is_pillar`]）；回填了才能全采。
//! 用药包则是分段采法：不留矿柱、快一倍，但有一部分矿石采丢了（见 [`sublevel_loses`]）。
//! 数值全部暂定。

/// 一层几格。
pub const LAYER: u32 = 25;
/// 一层的边长。
pub const SIDE: u32 = 5;
/// 从第几层起算深部、要通风。
pub const VENT_FROM: u32 = 32;
/// 从第几层起还要排水。
pub const DRAIN_FROM: u32 = 48;
/// 缺通风或排水时，一格花的时间是原来的几倍。
pub const STARVED_FACTOR: u64 = 3;

/// 井口旁边在转的设备。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Services {
    /// 扇风机。
    pub fan: bool,
    /// 水泵。
    pub pump: bool,
    /// 提升机。
    pub hoist: bool,
    /// 井下破碎机。
    pub crusher: bool,
}

/// 第 `index` 格在第几层。
pub fn layer(index: u32) -> u32 {
    index / LAYER
}

/// 挖第 `index` 格缺哪样必需的设备：（通风，排水）。
pub fn lacking(index: u32, s: Services) -> (bool, bool) {
    let layer = layer(index);
    (layer >= VENT_FROM && !s.fan, layer >= DRAIN_FROM && !s.pump)
}

/// 挖第 `index` 格要多少游戏毫秒，`base` 是地表的间隔。
pub fn interval_ms(base: u64, index: u32, s: Services) -> u64 {
    let layer = layer(index);
    let mut ms = base;
    if layer >= VENT_FROM {
        if !s.hoist {
            ms += base / 8 * (u64::from((layer - VENT_FROM) / 8) + 1);
        } else if s.crusher {
            ms -= base / 4;
        }
    }
    if lacking(index, s) != (false, false) {
        ms *= STARVED_FACTOR;
    }
    ms
}

/// 房柱法里这一格是不是要留着的矿柱：行和列都是偶数，每层二十五格留九格。
pub fn is_pillar(index: u32) -> bool {
    let x = index % SIDE;
    let z = index % LAYER / SIDE;
    x % 2 == 0 && z % 2 == 0
}

/// 分段采法里这一格是不是采丢了：每三格丢一格。
pub fn sublevel_loses(index: u32) -> bool {
    index % 3 == 2
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Services = Services {
        fan: false,
        pump: false,
        hoist: false,
        crusher: false,
    };
    const ALL: Services = Services {
        fan: true,
        pump: true,
        hoist: true,
        crusher: false,
    };

    fn at(layer: u32) -> u32 {
        layer * LAYER
    }

    #[test]
    fn the_open_pit_needs_nothing() {
        assert_eq!(interval_ms(2000, at(31), NONE), 2000);
    }

    #[test]
    fn deep_layers_slow_down_without_a_fan_and_deeper_ones_without_a_pump() {
        let fan = Services { fan: true, ..NONE };
        assert_eq!(interval_ms(2000, at(32), NONE), (2000 + 250) * 3);
        assert_eq!(interval_ms(2000, at(32), fan), 2250);
        assert_eq!(interval_ms(2000, at(48), fan), (2000 + 750) * 3);
        assert_eq!(interval_ms(2000, at(63), ALL), 2000);
    }

    #[test]
    fn a_crusher_only_helps_when_there_is_a_hoist_to_fill() {
        let crushed = Services {
            crusher: true,
            ..ALL
        };
        assert_eq!(interval_ms(2000, at(40), crushed), 1500);
        assert_eq!(interval_ms(2000, at(31), crushed), 2000);
        let no_hoist = Services {
            hoist: false,
            ..crushed
        };
        assert_eq!(interval_ms(2000, at(32), no_hoist), 2250);
    }

    #[test]
    fn room_and_pillar_leaves_nine_of_twenty_five() {
        let left = (0..LAYER).filter(|&i| is_pillar(at(40) + i)).count();
        assert_eq!(left, 9);
    }

    #[test]
    fn sublevel_mining_takes_more_than_pillars_leave_but_less_than_fill() {
        let got = (0..LAYER).filter(|&i| !sublevel_loses(at(40) + i)).count();
        assert!(got > 25 - 9 && got < 25, "{got}");
    }
}
