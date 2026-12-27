//! 缆绳和爬升器的画面数据：缆放到哪、车走到哪。
//!
//! 单机直接读，联机由服务端算好随 `MWG1` 回给客户端；高度只在这里算，两边画得一样。

use mw_world::{coord, BlockPos, Coord};

use crate::FactoryState;

/// 画面上一段缆有多高，格。
pub const SEGMENT_TALL: u8 = 16;

/// 一根缆和缆上的爬升器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TetherMark {
    /// 锚点上面那一格，缆从这里往上。
    pub base: [Coord; 3],
    /// 接到地面一共几段。
    pub segments: u8,
    /// 已经从轨道放下几段。
    pub lowered: u8,
    /// 装了爬升器。
    pub climber: bool,
    /// 单程毫秒。
    pub total_ms: u32,
    /// 这一班走了多少毫秒，前一半上行后一半下行；没有班次为零。
    pub gone_ms: u32,
    /// 是不是在走。
    pub moving: bool,
}

impl TetherMark {
    /// 又过了 `ms` 毫秒：在走的往前走，最多走完这一班。
    pub fn after(mut self, ms: u32) -> Self {
        if self.moving {
            let end = self.total_ms.saturating_mul(2);
            self.gone_ms = self.gone_ms.saturating_add(ms).min(end);
        }
        self
    }

    /// 缆下端和上端离 `base` 多高，格。缆从上往下放。
    pub fn cable(&self) -> [f64; 2] {
        let tall = f64::from(SEGMENT_TALL);
        let top = f64::from(self.segments) * tall;
        [top - f64::from(self.lowered) * tall, top]
    }

    /// 上行装着货舱。
    pub fn loaded(&self) -> bool {
        self.gone_ms > 0 && self.gone_ms < self.total_ms
    }

    /// 爬升器离 `base` 多高，格。
    pub fn height(&self) -> f64 {
        let total = self.total_ms.max(1);
        let gone = self.gone_ms.min(total.saturating_mul(2));
        let share = if gone <= total {
            gone
        } else {
            total.saturating_mul(2) - gone
        };
        self.cable()[1] * f64::from(share) / f64::from(total)
    }
}

impl FactoryState {
    /// 锚点在 `center` 水平 `radius` 格以内、放过缆的缆绳。
    pub fn tether_marks(&self, center: [Coord; 3], radius: i32) -> Vec<TetherMark> {
        let near = |p: BlockPos| {
            let off = |a: Coord, b: Coord| (a - b).abs() <= coord(radius);
            off(p.x, center[0]) && off(p.z, center[2])
        };
        let views = self.tether.views().filter(|(p, _)| near(*p));
        let ms = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        views
            .filter(|(_, v)| v.lowered > 0)
            .map(|(p, v)| TetherMark {
                base: [p.x, p.y + 1, p.z],
                segments: v.segments.min(255) as u8,
                lowered: v.lowered.min(255) as u8,
                climber: v.climber,
                total_ms: ms(v.one_way_ms),
                gone_ms: ms(v.ride_ms),
                moving: v.haul.is_some() && v.stall.is_none(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cable_comes_down_from_above_and_the_car_goes_up_and_back() {
        let mark = TetherMark {
            base: [0, 65, 0],
            segments: 38,
            lowered: 2,
            climber: true,
            total_ms: 1_000,
            gone_ms: 0,
            moving: true,
        };
        assert_eq!(mark.cable(), [576., 608.]);
        assert_eq!(mark.height(), 0.);
        assert_eq!(mark.after(500).height(), 304.);
        assert_eq!(mark.after(1_500).height(), 304.);
        assert!(mark.after(500).loaded() && !mark.after(1_500).loaded());
        assert_eq!(mark.after(9_000).height(), 0.);
    }
}
