//! 世界里的一点：整数格加格内偏移，离原点多远精度都一样。

use mw_coord::Coord;

/// 世界坐标里的一点。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPoint {
    /// 所在的格。
    pub cell: [Coord; 3],
    /// 格内偏移，各分量在 `[0, 1)`。
    pub off: [f64; 3],
}

impl WorldPoint {
    /// 由整数格和任意大小的偏移组成，偏移会归整到 `[0, 1)`。
    #[must_use]
    pub fn new(cell: [Coord; 3], off: [f64; 3]) -> Self {
        let mut point = Self { cell, off };
        for axis in 0..3 {
            let whole = point.off[axis].floor();
            point.cell[axis] = point.cell[axis].saturating_add(whole as Coord);
            point.off[axis] -= whole;
            // 极小的负数减去 -1 会舍入成 1.0。
            if point.off[axis] >= 1.0 {
                point.cell[axis] = point.cell[axis].saturating_add(1);
                point.off[axis] = 0.0;
            }
        }
        point
    }

    /// 平移若干格。
    #[must_use]
    pub fn moved(self, by: [f64; 3]) -> Self {
        let off = [0, 1, 2].map(|a| self.off[a] + by[a]);
        Self::new(self.cell, off)
    }

    /// 相对某个双精度位置（例如船体姿态原点）的位移，整数部分先相减。
    #[must_use]
    pub fn from_origin(self, origin: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|a| {
            let whole = origin[a].floor();
            self.cell[a].saturating_sub(whole as Coord) as f64 + (self.off[a] - (origin[a] - whole))
        })
    }
}
