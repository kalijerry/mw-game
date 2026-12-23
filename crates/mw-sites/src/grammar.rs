//! 引擎 B：纯整数参数化形状文法核心算子（拱券、圆环、八角环与收分扩冠）。
//!
//! 所有算子均只使用纯整数算术（`i64` / `i128`，零 `f32` / `f64`），
//! 输出到 [`Piece`] 中间表示，供编译器按 `16×16×16` 区块分桶栅格化。

pub use crate::grammar_forms::{
    perimeter_ring_xz, roof, spiral_stair, spiral_stair_cells, straight_stair_cells, RoofStyle,
};
pub use crate::grammar_support::{
    bridge_piers, buttress, cantilever, extrude_y, BridgePier, BridgePlan,
};
use crate::ir::{Axis2, Piece};
use crate::palette::MatToken;

/// 整数抛物线拱券高度：`y = rise - (dx*dx*rise)/(half*half)`（`i128` 防溢出且严格左右对称）。
pub fn arch_parabola_y(dx: i64, half: i64, rise: i64) -> i64 {
    if half <= 0 || rise <= 0 {
        return 0;
    }
    let h = i128::from(half);
    let d = i128::from(dx).abs();
    if d >= h {
        return 0;
    }
    let r = i128::from(rise);
    let (mut sd, mut sh) = (d, h);
    while sd
        .checked_mul(sd)
        .and_then(|sq| sq.checked_mul(r))
        .is_none()
        || sh.checked_mul(sh).is_none()
    {
        sd >>= 1;
        sh >>= 1;
        if sh == 0 {
            return r as i64;
        }
    }
    let drop = (sd * sd * r) / (sh * sh);
    (r - drop).max(0) as i64
}

/// 构造沿水平轴展开的抛物线拱券 [`Piece::Arch`]。
pub fn arch(
    origin: [i16; 3],
    span: u8,
    rise: u8,
    depth: u8,
    axis: Axis2,
    token: MatToken,
) -> Piece {
    Piece::Arch {
        origin,
        span,
        rise,
        depth: depth.max(1),
        axis,
        token,
    }
}

/// 栅格化单个拱券的局部坐标点列表（严格左右对称，相邻高度跳变自动竖向补齐）。
pub fn arch_cells(origin: [i16; 3], span: u8, rise: u8, depth: u8, axis: Axis2) -> Vec<[i16; 3]> {
    let mut out = Vec::new();
    let d_max = i16::from(depth.max(1));
    if span == 0 {
        let y = origin[1].saturating_add(i16::from(rise));
        for d in 0..d_max {
            out.push(match axis {
                Axis2::X => [origin[0], y, origin[2].saturating_add(d)],
                Axis2::Z => [origin[0].saturating_add(d), y, origin[2]],
            });
        }
        return out;
    }
    let s = i128::from(span);
    let r = i128::from(rise);
    let heights: Vec<i16> = (0..=i16::from(span))
        .map(|i| {
            let c = (2 * i128::from(i) - s).abs();
            (r - (c * c * r) / (s * s)).max(0) as i16
        })
        .collect();
    for (idx, &yh) in heights.iter().enumerate() {
        let i = idx as i16;
        let lo = if idx > 0 && heights[idx - 1] + 1 < yh {
            heights[idx - 1] + 1
        } else if idx + 1 < heights.len() && heights[idx + 1] + 1 < yh {
            heights[idx + 1] + 1
        } else {
            yh
        };
        for yo in lo..=yh {
            for d in 0..d_max {
                out.push(match axis {
                    Axis2::X => [
                        origin[0].saturating_add(i),
                        origin[1].saturating_add(yo),
                        origin[2].saturating_add(d),
                    ],
                    Axis2::Z => [
                        origin[0].saturating_add(d),
                        origin[1].saturating_add(yo),
                        origin[2].saturating_add(i),
                    ],
                });
            }
        }
    }
    out
}

/// 构造圆环原语 [`Piece::Ring`]。
pub fn ring(base: [i16; 3], radius: u8, height: u8, thickness: u8, token: MatToken) -> Piece {
    Piece::Ring {
        base,
        radius,
        height: height.max(1),
        thickness: thickness.max(1),
        token,
    }
}

/// 整数圆环水平偏移点列表（四象限严格对称，使用 `i128` 平方距离判定）。
pub fn ring_points_xz(radius: u8, thickness: u8) -> Vec<[i16; 2]> {
    let r = i16::from(radius);
    if r == 0 {
        return vec![[0, 0]];
    }
    let outer_sq = i128::from(r) * i128::from(r);
    let filled = thickness >= radius;
    let inner = i128::from(radius.saturating_sub(thickness.max(1)));
    let inner_sq = inner * inner;
    let mut out = Vec::new();
    for dz in -r..=r {
        for dx in -r..=r {
            let d2 = i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz);
            if d2 <= outer_sq && (filled || d2 > inner_sq) {
                out.push([dx, dz]);
            }
        }
    }
    out
}

/// 整数八角环水平偏移点列表（切角阈值 `3 * r / 2`）。
pub fn octagon_ring_points(radius: u8, thickness: u8) -> Vec<[i16; 2]> {
    let r = i16::from(radius);
    if r == 0 {
        return vec![[0, 0]];
    }
    let cut = (r * 3) / 2;
    let inner = r.saturating_sub(i16::from(thickness.max(1)));
    let inner_cut = (inner * 3) / 2;
    let filled = thickness >= radius;
    let mut out = Vec::new();
    for dz in -r..=r {
        for dx in -r..=r {
            let (ax, az) = (dx.abs(), dz.abs());
            let in_out = ax <= r && az <= r && ax + az <= cut;
            let in_in = !filled && ax <= inner && az <= inner && ax + az <= inner_cut;
            if in_out && !in_in {
                out.push([dx, dz]);
            }
        }
    }
    out
}

/// 水平矩形向内收分（保证 `min <= max`）。
pub fn inset_rect(min: [i16; 2], max: [i16; 2], dx: i16, dz: i16) -> ([i16; 2], [i16; 2]) {
    let cx = min[0].saturating_add(max[0]).div_euclid(2);
    let cz = min[1].saturating_add(max[1]).div_euclid(2);
    (
        [
            min[0].saturating_add(dx).min(cx),
            min[1].saturating_add(dz).min(cz),
        ],
        [
            max[0].saturating_sub(dx).max(cx),
            max[1].saturating_sub(dz).max(cz),
        ],
    )
}

/// 水平矩形向外扩冠。
pub fn flare_rect(min: [i16; 2], max: [i16; 2], dx: i16, dz: i16) -> ([i16; 2], [i16; 2]) {
    (
        [min[0].saturating_sub(dx), min[1].saturating_sub(dz)],
        [max[0].saturating_add(dx), max[1].saturating_add(dz)],
    )
}
