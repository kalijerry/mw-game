//! 随气候连续变化的地形起伏。使用 Q12 平滑气候值在气候表的格心上做五次平滑双线性插值，
//! 主、变体两张表再按变体噪声平滑混合，跨生态过渡无折痕与接缝。

use crate::biome::Relief;
use crate::climate::{LatticeClimate, BIOME_TABLE};
use crate::smooth_noise::{mix_q12, smoothstep_q12, value2_q12, SCALE};

/// 相邻两档格心之间的气候值距离（Q12）。
const TIER_SPAN_Q12: i64 = 400 * SCALE;
/// 变体噪声在 ±这个值以内时两张表平滑混合（Q12）。
const BLEND_Q12: i64 = 180 * SCALE;

fn axis_q12(v_q12: i64) -> (usize, usize, i64) {
    let p = (v_q12 + 2 * TIER_SPAN_Q12).clamp(0, 4 * TIER_SPAN_Q12);
    let i = (p / TIER_SPAN_Q12).min(3);
    let f = p - i * TIER_SPAN_Q12;
    (
        i as usize,
        i as usize + 1,
        smoothstep_q12(f, 0, TIER_SPAN_Q12),
    )
}

/// 返回 Q12 缩放后的起伏 `(hills_q12, peaks_q12)`，供高度计算避免中间取整。
pub(crate) fn relief_q12_at(c: &LatticeClimate, seed: i64, x: i64, z: i64) -> (i64, i64) {
    let t = &c.temperature;
    let h = &c.humidity;
    let v = &c.variety;
    let temp = value2_q12(t.version, seed, t.purpose, t.spacing, t.amp, x, z);
    let hum = value2_q12(h.version, seed, h.purpose, h.spacing, h.amp, x, z);
    let var = value2_q12(v.version, seed, v.purpose, v.spacing, v.amp, x, z);
    let (t0, t1, ft) = axis_q12(temp);
    let (h0, h1, fh) = axis_q12(hum);
    let w = smoothstep_q12(var, -BLEND_Q12, BLEND_Q12);
    let cell = |ti: usize, hi: usize| {
        let (a, b) = BIOME_TABLE[ti][hi];
        let (a, b) = (a.relief(), b.relief());
        (
            mix_q12(a.hills * SCALE, b.hills * SCALE, w),
            mix_q12(a.peaks * SCALE, b.peaks * SCALE, w),
        )
    };
    let (a, b, c2, d) = (cell(t0, h0), cell(t0, h1), cell(t1, h0), cell(t1, h1));
    let hills = mix_q12(mix_q12(a.0, b.0, fh), mix_q12(c2.0, d.0, fh), ft);
    let peaks = mix_q12(mix_q12(a.1, b.1, fh), mix_q12(c2.1, d.1, fh), ft);
    (hills, peaks)
}

/// 该列的起伏（整数百分比）。
#[allow(dead_code)]
pub fn relief_at(c: &LatticeClimate, seed: i64, x: i64, z: i64) -> Relief {
    let (hills, peaks) = relief_q12_at(c, seed, x, z);
    Relief {
        hills: (hills + SCALE / 2).div_euclid(SCALE),
        peaks: (peaks + SCALE / 2).div_euclid(SCALE),
    }
}
