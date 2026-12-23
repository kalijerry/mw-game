//! 纯整数分段胶囊距离平方场、沿程束胀-束缩调制与防溢出包围盒计算。
//!
//! 全部运算严格使用 `i64` / `i128` 与 `Q10 = 1024` 定点比例，零浮点、零随机状态，
//! 在 `mw-coord` `wide` 64 位大坐标下不会发生乘法或减法溢出。

use crate::hash::{below, hash3_versioned};
use crate::vein_types::{Vec3i, VeinAabb, VeinCapsule, SALT_VEIN_INCLUSION, VEIN_VERSION};

/// 定点单位 `1.0`（`1024`）。
pub const Q10: i64 = 1024;
const Q10_I128: i128 = 1024;

/// 纯整数三角波，输入相位任意整数，返回 `[-1024, 1024]`。
pub const fn tri_wave_q10(phase: i64) -> i64 {
    let m = phase.rem_euclid(Q10);
    if m < 256 {
        m * 4
    } else if m < 768 {
        Q10 - (m - 256) * 4
    } else {
        -Q10 + (m - 768) * 4
    }
}

/// 单段变半径胶囊在采样点 `p` 处的定点求值结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentEval {
    /// 缩放后距离平方（单位：`(1/1024 格)^2`）。
    pub dist2_q20: i128,
    /// 投影参数 `t ∈ [0, 1024]`。
    pub t_q10: i64,
    /// 含束胀-束缩调制后的有效半径（`Q10 = 1024` 为 1 格）。
    pub r_eff_q10: i64,
}

/// 纯整数点到变半径胶囊线段的距离平方求值（先转 `i128` 做差防 `wide` 溢出）。
pub fn eval_capsule(p: Vec3i, seg: &VeinCapsule, scale_q10: [i64; 3]) -> SegmentEval {
    let sx = i128::from(scale_q10[0].max(1));
    let sy = i128::from(scale_q10[1].max(1));
    let sz = i128::from(scale_q10[2].max(1));

    let ux = (i128::from(p.x) - i128::from(seg.a.x)) * sx;
    let uy = (i128::from(p.y) - i128::from(seg.a.y)) * sy;
    let uz = (i128::from(p.z) - i128::from(seg.a.z)) * sz;

    let vx = (i128::from(seg.b.x) - i128::from(seg.a.x)) * sx;
    let vy = (i128::from(seg.b.y) - i128::from(seg.a.y)) * sy;
    let vz = (i128::from(seg.b.z) - i128::from(seg.a.z)) * sz;

    let len2 = vx
        .saturating_mul(vx)
        .saturating_add(vy.saturating_mul(vy))
        .saturating_add(vz.saturating_mul(vz));
    let t_q10 = if len2 == 0 {
        0
    } else {
        let dot = ux
            .saturating_mul(vx)
            .saturating_add(uy.saturating_mul(vy))
            .saturating_add(uz.saturating_mul(vz));
        let clamped = dot.clamp(0, len2);
        (clamped / (len2 / Q10_I128).max(1)).clamp(0, Q10_I128) as i64
    };
    let t_i = i128::from(t_q10);
    let dx = ux - vx * t_i / Q10_I128;
    let dy = uy - vy * t_i / Q10_I128;
    let dz = uz - vz * t_i / Q10_I128;
    let dist2_q20 = dx
        .saturating_mul(dx)
        .saturating_add(dy.saturating_mul(dy))
        .saturating_add(dz.saturating_mul(dz));

    let base_r =
        (i128::from(seg.r_a_q10) * (Q10_I128 - t_i) + i128::from(seg.r_b_q10) * t_i) / Q10_I128;
    let mod_r = if seg.pinch_cycles > 0 && seg.pinch_amp_q10 > 0 {
        // env 归一化至 [0, 1024]，端点归零、中点为 1024，确保束胀-束缩实际生效。
        let env = (t_q10 * (Q10 - t_q10)) / (Q10 / 4);
        let wave = tri_wave_q10(seg.pinch_phase + t_q10 * seg.pinch_cycles);
        (i128::from(seg.pinch_amp_q10) * i128::from(wave) * i128::from(env)) / (Q10_I128 * Q10_I128)
    } else {
        0
    };
    let r_eff_q10 = (base_r + mod_r).max(0) as i64;
    SegmentEval {
        dist2_q20,
        t_q10,
        r_eff_q10,
    }
}

/// 由距离平方与有效半径计算归一化比值 `ratio_q10`（`<= 1024` 为命中体内）。
///
/// 半径为 `0`（如尖灭端点）时仅当距离平方严格为 `0` 才命中。
pub fn capsule_ratio_q10(eval: SegmentEval) -> Option<i64> {
    if eval.r_eff_q10 <= 0 {
        return (eval.dist2_q20 == 0).then_some(Q10);
    }
    let r = i128::from(eval.r_eff_q10);
    let r2 = r.saturating_mul(r);
    if eval.dist2_q20 > r2 {
        return None;
    }
    let d = (eval.dist2_q20.max(0) as u128).isqrt() as i128;
    Some(((d * Q10_I128) / r).clamp(0, Q10_I128) as i64)
}

/// 按各向异性缩放 `scale_q10` 计算单段胶囊外扩 `pad` 格后的闭区间包围盒。
pub fn capsule_aabb_scaled(seg: &VeinCapsule, scale_q10: [i64; 3], pad: i64) -> VeinAabb {
    let max_r_q10 = seg
        .r_a_q10
        .max(seg.r_b_q10)
        .saturating_add(seg.pinch_amp_q10);
    let extra = pad.max(0);
    let margin = |s: i64| {
        let sc = s.max(1);
        ((max_r_q10 + sc - 1) / sc).saturating_add(extra)
    };
    let (mx, my, mz) = (
        margin(scale_q10[0]),
        margin(scale_q10[1]),
        margin(scale_q10[2]),
    );
    VeinAabb::new(
        Vec3i::new(
            seg.a.x.min(seg.b.x).saturating_sub(mx),
            seg.a.y.min(seg.b.y).saturating_sub(my),
            seg.a.z.min(seg.b.z).saturating_sub(mz),
        ),
        Vec3i::new(
            seg.a.x.max(seg.b.x).saturating_add(mx),
            seg.a.y.max(seg.b.y).saturating_add(my),
            seg.a.z.max(seg.b.z).saturating_add(mz),
        ),
    )
}

/// 等比缩放（`[Q10; 3]`）下单段胶囊外扩 `pad` 格后的闭区间包围盒。
pub fn capsule_aabb(seg: &VeinCapsule, pad: i64) -> VeinAabb {
    capsule_aabb_scaled(seg, [Q10; 3], pad)
}

/// 按各向异性缩放 `scale_q10` 归并多段胶囊的整体包围盒；空切片返回原点单格盒。
pub fn union_aabb_scaled(capsules: &[VeinCapsule], scale_q10: [i64; 3], pad: i64) -> VeinAabb {
    let Some(first) = capsules.first() else {
        return VeinAabb::new(Vec3i::new(0, 0, 0), Vec3i::new(0, 0, 0));
    };
    let mut acc = capsule_aabb_scaled(first, scale_q10, pad);
    for seg in &capsules[1..] {
        let b = capsule_aabb_scaled(seg, scale_q10, pad);
        acc = VeinAabb::new(
            Vec3i::new(
                acc.min.x.min(b.min.x),
                acc.min.y.min(b.min.y),
                acc.min.z.min(b.min.z),
            ),
            Vec3i::new(
                acc.max.x.max(b.max.x),
                acc.max.y.max(b.max.y),
                acc.max.z.max(b.max.z),
            ),
        );
    }
    acc
}

/// 等比缩放（`[Q10; 3]`）下归并多段胶囊的整体包围盒。
pub fn union_aabb(capsules: &[VeinCapsule], pad: i64) -> VeinAabb {
    union_aabb_scaled(capsules, [Q10; 3], pad)
}

/// 3D 整数格点夹石噪声，返回 `[0, 1024)`（绑定 `version = 2` 与 `SALT_VEIN_INCLUSION`）。
pub fn inclusion_noise_q10(seed: i64, p: Vec3i) -> i64 {
    below(
        hash3_versioned(VEIN_VERSION, seed, SALT_VEIN_INCLUSION, p.x, p.y, p.z),
        Q10 as u64,
    ) as i64
}

/// 判断坐标 `p` 是否落在任意胶囊的内部或边界。
pub fn any_capsule_contains(p: Vec3i, capsules: &[VeinCapsule], scale_q10: [i64; 3]) -> bool {
    capsules
        .iter()
        .any(|s| capsule_ratio_q10(eval_capsule(p, s, scale_q10)).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsule_math_handles_wide_coordinates_without_overflow() {
        let base = 1_000_000_000_i64;
        let seg = VeinCapsule {
            a: Vec3i::new(base, 32, -base),
            b: Vec3i::new(base + 24, 48, -base + 8),
            r_a_q10: 3 * Q10,
            r_b_q10: 2 * Q10,
            is_stringer: false,
            pinch_amp_q10: Q10 / 2,
            pinch_cycles: 2,
            pinch_phase: 128,
        };
        let e = eval_capsule(Vec3i::new(base + 12, 40, -base + 4), &seg, [Q10; 3]);
        assert!(e.dist2_q20 <= 1_024 * 1_024);
        assert!(capsule_ratio_q10(e).is_some());
        let far = eval_capsule(Vec3i::new(base + 100, 40, -base), &seg, [Q10; 3]);
        assert_eq!(capsule_ratio_q10(far), None);
    }

    #[test]
    fn tri_wave_stays_bounded() {
        for ph in [-2048, -1024, -256, 0, 128, 256, 512, 768, 1023, 2049] {
            let v = tri_wave_q10(ph);
            assert!((-Q10..=Q10).contains(&v), "{ph} -> {v}");
        }
    }

    #[test]
    fn pinch_envelope_modulates_above_and_below_base_radius() {
        let seg = VeinCapsule {
            a: Vec3i::new(0, 32, 0),
            b: Vec3i::new(64, 32, 0),
            r_a_q10: 3 * Q10,
            r_b_q10: 3 * Q10,
            is_stringer: false,
            pinch_amp_q10: Q10,
            pinch_cycles: 3,
            pinch_phase: 0,
        };
        let (mut saw_above, mut saw_below) = (false, false);
        for x in 1..64 {
            let r = eval_capsule(Vec3i::new(x, 32, 0), &seg, [Q10; 3]).r_eff_q10;
            saw_above |= r > 3 * Q10;
            saw_below |= r < 3 * Q10;
        }
        assert!(
            saw_above && saw_below,
            "pinch modulation must swell and pinch"
        );
        assert_eq!(eval_capsule(seg.a, &seg, [Q10; 3]).r_eff_q10, 3 * Q10);
        assert_eq!(eval_capsule(seg.b, &seg, [Q10; 3]).r_eff_q10, 3 * Q10);
    }

    #[test]
    fn scaled_aabb_covers_anisotropic_stratiform_reach() {
        let seg = VeinCapsule {
            a: Vec3i::new(-24, 48, 0),
            b: Vec3i::new(24, 48, 0),
            r_a_q10: 6 * Q10,
            r_b_q10: 6 * Q10,
            is_stringer: false,
            pinch_amp_q10: Q10 / 2,
            pinch_cycles: 2,
            pinch_phase: 0,
        };
        let scale = [Q10 / 2, Q10 * 3, Q10 / 2];
        let aabb = capsule_aabb_scaled(&seg, scale, 2);
        for (x, z) in [(34, 0), (36, 0), (0, 10), (0, 12)] {
            let p = Vec3i::new(x, 48, z);
            if capsule_ratio_q10(eval_capsule(p, &seg, scale)).is_some() {
                assert!(aabb.contains(p), "scaled AABB clipped hit at {p:?}");
            }
        }
    }
}
