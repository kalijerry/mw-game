//! 纯整数 Q12 定点数平滑噪声原语：五次缓动、二维梯度噪声、毕达哥拉斯旋转与亚格值噪声。
//!
//! 全部运算仅使用整数（关键中间项使用 `i128`/`u128`），不包含浮点、墙钟或线程依赖。
//! 坐标在极大世界边界（如 `HORIZONTAL_LIMIT`）及亚格偏移下仍保持确定性与零溢出。

use crate::hash::{below, Partial};

/// Q12 定点数缩放因子：`1.0` 对应 `4096`。
pub const SCALE: i64 = 4096;

/// 亚格坐标缩放因子：`1` 格对应 `16` 个亚格（Q4）。
pub const SUB_SCALE: i128 = 16;

/// 内部五次缓动计算使用的 Q16 缩放因子。
const Q16: i64 = 65_536;

/// 16 方向定长整数梯度表（Q8，半径约 `256`）。
const GRADS_Q8: [(i128, i128); 16] = [
    (256, 0),
    (237, 98),
    (181, 181),
    (98, 237),
    (0, 256),
    (-98, 237),
    (-181, 181),
    (-237, 98),
    (-256, 0),
    (-237, -98),
    (-181, -181),
    (-98, -237),
    (0, -256),
    (98, -237),
    (181, -181),
    (237, -98),
];

/// 五次平滑曲线 `t^3 * (t * (6t - 15) + 10)`，输入为 `i128` 偏移与间距，返回 `0..=SCALE`。
///
/// 满足 `f(0) = 0`、`f(s/2) = 2048`、`f(s) = 4096`，严格对称且两端一、二阶导数为零。
#[inline]
pub fn fade_q12_i128(offset: i128, spacing: i128) -> i64 {
    if spacing <= 0 {
        return if offset >= 0 { SCALE } else { 0 };
    }
    let o = offset.clamp(0, spacing);
    let near = o.min(spacing - o);
    // 只算前半段。常用间距下分子小于 2^32，宽间距仍用原精度除法。
    // 取整后的 t 在 0..=32768，多项式的所有中间项都装得下 i64。
    let t = if spacing <= 65_536 {
        let s = spacing as u32;
        i64::from(((near as u32) * Q16 as u32 + s / 2) / s)
    } else {
        ((near * i128::from(Q16) + spacing / 2) / spacing) as i64
    };
    let t2 = (t * t + (1 << 15)) >> 16;
    let t3 = (t2 * t + (1 << 15)) >> 16;
    let inner = (((6 * t - 15 * Q16) * t + (1 << 15)) >> 16) + 10 * Q16;
    let weight = ((t3 * inner + (1 << 19)) >> 20).clamp(0, SCALE);
    if o == near {
        weight
    } else {
        SCALE - weight
    }
}

/// 五次平滑曲线 `t^3 * (t * (6t - 15) + 10)`，返回 Q12 权重 `0..=4096`。
pub fn fade_q12(offset: i64, spacing: i64) -> i64 {
    fade_q12_i128(i128::from(offset), i128::from(spacing))
}

/// 在 Q12 空间对 `from` 与 `to` 按 `weight_q12`（`0..=SCALE`）做无偏线性混合。
#[inline]
pub fn mix_q12(from: i64, to: i64, weight_q12: i64) -> i64 {
    let (a, b, w) = (
        i128::from(from),
        i128::from(to),
        i128::from(weight_q12.clamp(0, SCALE)),
    );
    (a + (((b - a) * w + i128::from(SCALE / 2)) >> 12)) as i64
}

/// 五次平滑阶跃函数，支持升序与降序边界，返回 Q12 权重 `0..=SCALE`。
pub fn smoothstep_q12(x: i64, edge0: i64, edge1: i64) -> i64 {
    if edge1 == edge0 {
        return if x >= edge0 { SCALE } else { 0 };
    }
    let (xi, e0, e1) = (i128::from(x), i128::from(edge0), i128::from(edge1));
    if e1 > e0 {
        fade_q12_i128(xi - e0, e1 - e0)
    } else {
        SCALE - fade_q12_i128(xi - e1, e0 - e1)
    }
}

/// 平滑绝对值 `sqrt(v^2 + eps^2)`，避免山脊与河槽零点处出现折痕。
#[inline]
pub fn smooth_abs_q12(v: i64, eps: i64) -> i64 {
    let (vi, ei) = (u128::from(v.unsigned_abs()), u128::from(eps.unsigned_abs()));
    (vi * vi + ei * ei).isqrt() as i64
}

/// 平滑正部函数 `max(0, v)` 的无折痕近似：`(sqrt(v^2 + eps^2) + v - eps) / 2`。
#[inline]
pub fn smooth_pos_q12(v: i64, eps: i64) -> i64 {
    let r = i128::from(smooth_abs_q12(v, eps));
    let base = i128::from(eps.unsigned_abs());
    (((r + i128::from(v)) >> 1) - (base >> 1)).max(0) as i64
}

#[inline]
fn cell_state(
    ver: u32,
    seed: i64,
    purpose: u32,
    s: i128,
    sx: i128,
    sz: i128,
) -> (Partial, Partial, i64, i128, i128, i64, i64) {
    let split = |p: i128| match (i64::try_from(p), i64::try_from(s)) {
        (Ok(p), Ok(s)) => (i128::from(p.div_euclid(s)), i128::from(p.rem_euclid(s))),
        _ => (p.div_euclid(s), p.rem_euclid(s)),
    };
    let (gx, ox) = split(sx);
    let (gz, oz) = split(sz);
    let start = Partial::new_versioned(ver, seed, purpose);
    let west = start.with(gx as i64).with(0);
    let east = start.with((gx + 1) as i64).with(0);
    (
        west,
        east,
        gz as i64,
        ox,
        oz,
        fade_q12_i128(ox, s),
        fade_q12_i128(oz, s),
    )
}

#[inline]
fn node_level(h: Partial, amp: i64) -> i64 {
    below(h.value(), 2 * amp as u64 + 1) as i64 - amp
}

#[inline]
fn grad_dot_q12(h: Partial, dx: i128, dz: i128, spacing_sub: i128, amp: i128) -> i64 {
    let (gx, gz) = GRADS_Q8[(h.value() & 15) as usize];
    let numerator = (gx * dx + gz * dz) * amp * 5793;
    let denominator = 256 * spacing_sub;
    match (i64::try_from(numerator), i64::try_from(denominator)) {
        (Ok(n), Ok(d)) => n / d,
        _ => (numerator / denominator) as i64,
    }
}

/// 在 Q4 亚格坐标 `(sx, sz)` 处采样二维五次梯度噪声（Q12），裁剪至 `[-amp * SCALE, amp * SCALE]`。
pub fn grad2_q12(
    version: u32,
    seed: i64,
    purpose: u32,
    spacing_sub: i128,
    amp: i64,
    sx: i128,
    sz: i128,
) -> i64 {
    let s = spacing_sub.max(1);
    let (west, east, gz, ox, oz, wx, wz) = cell_state(version, seed, purpose, s, sx, sz);
    let a = i128::from(amp);
    let n00 = grad_dot_q12(west.with(gz), ox, oz, s, a);
    let n10 = grad_dot_q12(east.with(gz), ox - s, oz, s, a);
    let n01 = grad_dot_q12(west.with(gz + 1), ox, oz - s, s, a);
    let n11 = grad_dot_q12(east.with(gz + 1), ox - s, oz - s, s, a);
    let limit = amp.saturating_mul(SCALE);
    mix_q12(mix_q12(n00, n10, wx), mix_q12(n01, n11, wx), wz).clamp(-limit, limit)
}

/// 毕达哥拉斯无损整数旋转包装的二维五次梯度噪声（Q12）。
///
/// 使用 `(1, 0, 1)`、`(3, 4, 5)`、`(5, 12, 13)`、`(8, 15, 17)` 四组无损旋转，零舍入误差。
#[allow(clippy::too_many_arguments)]
pub fn rotated_grad2_q12(
    version: u32,
    seed: i64,
    purpose: u32,
    spacing: i64,
    amp: i64,
    rot: u8,
    sx: i128,
    sz: i128,
) -> i64 {
    let (rx, rz, denom): (i128, i128, i128) = match rot & 3 {
        0 => (sx, sz, 1),
        1 => (3 * sx - 4 * sz, 4 * sx + 3 * sz, 5),
        2 => (5 * sx - 12 * sz, 12 * sx + 5 * sz, 13),
        _ => (8 * sx + 15 * sz, -15 * sx + 8 * sz, 17),
    };
    grad2_q12(
        version,
        seed,
        purpose,
        i128::from(spacing.max(1)) * SUB_SCALE * denom,
        amp,
        rx,
        rz,
    )
}

/// 在 Q4 亚格坐标 `(sx, sz)` 处采样二维五次值噪声（Q12），整格点处精确等于原 `Layer` 值乘 `SCALE`。
pub fn value2_q12_subblock(
    version: u32,
    seed: i64,
    purpose: u32,
    spacing: i64,
    amp: i64,
    sx: i128,
    sz: i128,
) -> i64 {
    let s = i128::from(spacing.max(1)) * SUB_SCALE;
    let (west, east, gz, _, _, wx, wz) = cell_state(version, seed, purpose, s, sx, sz);
    let v00 = node_level(west.with(gz), amp) * SCALE;
    let v10 = node_level(east.with(gz), amp) * SCALE;
    let v01 = node_level(west.with(gz + 1), amp) * SCALE;
    let v11 = node_level(east.with(gz + 1), amp) * SCALE;
    mix_q12(mix_q12(v00, v10, wx), mix_q12(v01, v11, wx), wz)
}

/// 在整格坐标 `(x, z)` 处采样二维五次值噪声（Q12）。
pub fn value2_q12(
    version: u32,
    seed: i64,
    purpose: u32,
    spacing: i64,
    amp: i64,
    x: i64,
    z: i64,
) -> i64 {
    let (sx, sz) = (i128::from(x) * SUB_SCALE, i128::from(z) * SUB_SCALE);
    value2_q12_subblock(version, seed, purpose, spacing, amp, sx, sz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lattice::Layer;

    #[test]
    fn fade_endpoints_midpoint_and_symmetry() {
        for s in [1, 16, 24, 96, 256, 640] {
            assert_eq!((fade_q12(0, s), fade_q12(s, s)), (0, SCALE));
            if s % 2 == 0 {
                assert_eq!(fade_q12(s / 2, s), SCALE / 2);
            }
            for o in 0..=s {
                assert_eq!(fade_q12(o, s) + fade_q12(s - o, s), SCALE, "s={s} o={o}");
            }
        }
        assert!(fade_q12(1, 256) < 4 && fade_q12(255, 256) > SCALE - 4);
    }

    #[test]
    fn value_matches_layer_nodes_and_rotated_grad_extreme() {
        let l = Layer::new(0x201, 384, 1000);
        for (gx, gz) in [(-2, 1), (-1, -1), (0, 0), (1, -2), (2, 2)] {
            let (x, z) = (gx * 384, gz * 384);
            assert_eq!(
                value2_q12(l.version, 7, l.purpose, l.spacing, l.amp, x, z),
                l.sample(7, x, z) * SCALE
            );
        }
        let edge = (1i128 << 30) * SUB_SCALE;
        for rot in 0..4 {
            let a = rotated_grad2_q12(1, 5, 0x102, 96, 20, rot, edge, -edge);
            assert_eq!(a, rotated_grad2_q12(1, 5, 0x102, 96, 20, rot, edge, -edge));
            assert!((-20 * SCALE..=20 * SCALE).contains(&a));
        }
    }
}
