//! 从 `flood` 拆出：`solve_internal_water`。

use super::*;

/// 求解舱内积水体积 `v_flood` 在局部上方向 `local_n` 下的水平自由液面位置、质心与自由液面二次矩。
pub(super) fn solve_internal_water(
    cells: &[Vector],
    v_flood: f32,
    local_n: Vector,
    has_free_surface: bool,
) -> (Vector, (f32, f32)) {
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for &c in cells {
        let proj = c.dot(local_n);
        lo = lo.min(proj - 0.87);
        hi = hi.max(proj + 0.87);
    }
    let ext = 0.5 * (local_n.x.abs() + local_n.y.abs() + local_n.z.abs());
    // 离液面超过半个格对角投影的格子不用切：不是全满就是全空。
    let fill = |d: f32| {
        if d >= ext + 1e-3 {
            (1.0, Vector::ZERO)
        } else if d <= -ext - 1e-3 {
            (0.0, Vector::ZERO)
        } else {
            cell_submerged(d, local_n)
        }
    };
    for _ in 0..SURFACE_ITERS {
        let mid = 0.5 * (lo + hi);
        let vol: f32 = cells.iter().map(|&c| fill(mid - c.dot(local_n)).0).sum();
        if vol < v_flood {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let h_int = 0.5 * (lo + hi);
    let (mut vol_sum, mut moment) = (0.0f32, Vector::ZERO);
    let (mut fs_a, mut sx, mut sz, mut sxx, mut szz) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for &c in cells {
        let d_int = h_int - c.dot(local_n);
        let (frac, off) = fill(d_int);
        if frac > 0.0 {
            vol_sum += frac;
            moment += (c + off) * frac;
        }
        let on_surface = (frac > 0.01 && frac < 0.99) || (frac >= 0.99 && d_int <= ext + 0.02);
        if has_free_surface && on_surface {
            fs_a += 1.0;
            sx += c.x;
            sz += c.z;
            sxx += c.x * c.x + 1.0 / 12.0;
            szz += c.z * c.z + 1.0 / 12.0;
        }
    }
    let com = if vol_sum > 1e-6 {
        moment / vol_sum
    } else {
        mean_pos(cells)
    };
    let fs_i = if fs_a > 0.0 {
        let (mx, mz) = (sx / fs_a, sz / fs_a);
        (
            (sxx - fs_a * mx * mx).max(0.0),
            (szz - fs_a * mz * mz).max(0.0),
        )
    } else {
        (0.0, 0.0)
    };
    (com, fs_i)
}
