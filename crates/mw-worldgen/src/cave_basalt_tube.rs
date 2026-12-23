//! A6 玄武岩六棱柱廊圆拱导管几何与柱高计算。
//!
//! 从 `cave_basalt` 拆出的内部模块，全部计算仅使用纯整数且显式绑定 `version = 2`。

use crate::hash::{below, hash2_versioned, hash3_versioned};

const VER: u32 = 2;
const HEX: i64 = 4;

/// A6 六棱柱底台与顶垂高度盐值。
pub const SALT_A6_COL_HEIGHT: u32 = 0xE89;
/// A6 六棱柱端面微抖动盐值。
pub const SALT_A6_COL_JITTER: u32 = 0xE8A;
/// A6 中央熔岩沟槽调制盐值。
pub const SALT_A6_TROUGH: u32 = 0xE8B;

/// A6 玄武岩六棱柱廊圆拱导管参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BasaltTube {
    /// 节点局部索引（用于柱高散列）。
    pub local: i64,
    /// 中心世界坐标与底面高度 `(cx, floor_y, cz)`。
    pub center: (i64, i64, i64),
    /// 定点单位方向 `(ux, uz)`（×1000）。
    pub dir: (i64, i64),
    /// 导管 `(长度 48..=96, 半宽 6..=12, 拱高 8..=13, 沟槽下凹)`。
    pub dims: (i64, i64, i64, i64),
}

impl BasaltTube {
    /// 计算世界坐标在导管轴向与横向上的定点投影 `(s, perp)`。
    pub const fn project(&self, x: i64, z: i64) -> (i64, i64) {
        let (dx, dz) = (x - self.center.0, z - self.center.2);
        let (ux, uz) = self.dir;
        (
            (dx * ux + dz * uz).div_euclid(1000),
            (dx * -uz + dz * ux).div_euclid(1000),
        )
    }

    /// 判定 `(perp, y)` 是否位于圆拱腔体截面内。
    pub const fn in_arch(&self, perp: i64, y: i64) -> bool {
        let (dy, hw, h) = (y - self.center.1, self.dims.1, self.dims.2);
        dy >= 0 && perp.abs() <= hw && dy * dy * hw * hw + perp * perp * h * h <= h * h * hw * hw
    }

    /// 判定导管影响盒是否与指定 AABB 相交。
    pub const fn in_aabb(&self, lo: (i64, i64, i64), hi: (i64, i64, i64)) -> bool {
        let (pad, (cx, fy, cz), (_, _, h, rec)) =
            (self.dims.0 / 2 + self.dims.1 + 4, self.center, self.dims);
        hi.0 >= cx - pad
            && lo.0 <= cx + pad
            && hi.2 >= cz - pad
            && lo.2 <= cz + pad
            && hi.1 >= fy - rec - 3
            && lo.1 <= fy + h + 2
    }

    /// 判定世界坐标 `(x, z)` 是否命中六棱晶格柱截面，并返回 `(in_col, col, row)`。
    pub const fn hex_cell(x: i64, z: i64) -> (bool, i64, i64) {
        let row = z.div_euclid(HEX);
        let odd = row & 1 == 1;
        let col = if odd { x + HEX / 2 } else { x }.div_euclid(HEX);
        let cx = col * HEX + HEX / 2 - if odd { HEX / 2 } else { 0 };
        let (dx, dz) = ((x - cx).abs(), (z - (row * HEX + HEX / 2)).abs());
        let sum = (dx + dz * 2) / 2;
        (if dx > sum { dx } else { sum } <= 2, col, row)
    }

    /// 计算指定六棱柱 `(col, row)` 的 `(底台高 1..=5, 顶垂高 0..=3)`。
    pub fn column_heights(&self, seed: i64, col: i64, row: i64) -> (i64, i64) {
        let hh = hash3_versioned(VER, seed, SALT_A6_COL_HEIGHT, col, row, self.local);
        let hj = hash2_versioned(VER, seed, SALT_A6_COL_JITTER, col, row);
        let fh = (1 + below(hh, 5) as i64 + below(hj, 3) as i64 - 1).clamp(1, 5);
        let ch = (below(hh.rotate_left(16), 4) as i64 + below(hj.rotate_left(16), 3) as i64 - 1)
            .clamp(0, 3);
        (fh, ch)
    }

    /// 计算轴向位置 `s` 处的中央熔岩沟半宽。
    pub(crate) fn trough_half(&self, seed: i64, s: i64) -> i64 {
        let h = hash2_versioned(VER, seed, SALT_A6_TROUGH, s.div_euclid(8), self.local);
        (self.dims.1 / 3 + below(h, 3) as i64 - 1).clamp(1, (self.dims.1 - 4).max(1))
    }
}
