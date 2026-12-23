//! 纯 Rust 双耳三维渲染：球头声学模型分数采样 ITD、对侧耳头影 ILD、前后与仰角频谱线索、
//! 以及左右去相关早期反射与空间混响。

use crate::dsp::{high_shelf, low_pass};
use mw_audio::Space;

/// 典型人头半径（米）。
const HEAD_RADIUS_M: f32 = 0.0875;
/// 空气中声速（米/秒）。
const SPEED_OF_SOUND_MPS: f32 = 343.0;
/// 混响尾音长度（秒）。
const TAIL_SEC: f32 = 0.38;
/// 混响湿声低通截止频率（赫兹）。
const REVERB_LP_HZ: f32 = 2_800.0;
/// 左耳早期反射抽头：`(延迟秒, 增益)`，互不成倍数以减少梳状染色。
const ECHOES_L: [(f32, f32); 4] = [(0.023, 0.30), (0.041, 0.22), (0.067, 0.16), (0.103, 0.11)];
/// 右耳早期反射抽头：`(延迟秒, 增益)`，与左耳抽头错开以去相关。
const ECHOES_R: [(f32, f32); 4] = [(0.029, 0.29), (0.053, 0.21), (0.079, 0.15), (0.113, 0.10)];
/// 声源位于正后方时的高频搁架转折频率（赫兹）。
const BACK_SHELF_HZ: f32 = 3_000.0;
/// 声源位于上方时的高频搁架转折频率（赫兹）。
const UP_SHELF_HZ: f32 = 5_000.0;
/// 声源位于下方时的高频搁架转折频率（赫兹）。
const DOWN_SHELF_HZ: f32 = 3_500.0;
/// 对侧耳在满偏角时的头影低通截止频率（赫兹）。
const SHADOW_LOW_HZ: f32 = 1_600.0;
/// 零侧向偏角参考高频（赫兹）。
const SHADOW_HIGH_HZ: f32 = 18_000.0;
/// 远场对侧耳满偏时的最大宽带衰减比例。
const MAX_ILD_ATTEN: f32 = 0.35;
/// 室内开关未显式给出混响比例时的默认混响量。
const ROOM_REVERB_DEFAULT: f32 = 0.35;

/// 计算球头近似耳间时间差（秒），基于水平侧向分量绝对值。
fn itd_seconds(abs_right: f32) -> f32 {
    let theta = abs_right.clamp(0.0, 1.0).asin();
    (HEAD_RADIUS_M / SPEED_OF_SOUND_MPS) * (theta + theta.sin())
}

/// 线性分数延迟采样，越界位置返回 `0.0`。
fn sample_delayed(src: &[f32], idx: usize, delay: f32) -> f32 {
    let pos = idx as f32 - delay;
    if pos < 0.0 || !pos.is_finite() {
        return 0.0;
    }
    let i0 = pos.floor() as usize;
    let frac = pos - i0 as f32;
    let s0 = src.get(i0).copied().unwrap_or(0.0);
    let s1 = src.get(i0 + 1).copied().unwrap_or(0.0);
    s0 + (s1 - s0) * frac
}

/// 对信号施加前后与仰角频谱线索滤波（保持左右对称）。
fn apply_spectral_cues(samples: &mut [f32], rate: u32, up: f32, front: f32, focus: f32) {
    if front < 0.0 {
        let back = (-front * focus).clamp(0.0, 1.0);
        if back > 1e-4 {
            high_shelf(samples, rate, BACK_SHELF_HZ, 1.0 - 0.55 * back);
        }
    }
    let elev = (up * focus).clamp(-1.0, 1.0);
    if elev > 1e-4 {
        high_shelf(samples, rate, UP_SHELF_HZ, 1.0 + 0.35 * elev);
        let norm = 1.0 / (1.0 + 0.25 * elev);
        for s in samples.iter_mut() {
            *s *= norm;
        }
    } else if elev < -1e-4 {
        high_shelf(samples, rate, DOWN_SHELF_HZ, 1.0 + 0.45 * elev);
    }
}

/// 解析本次渲染生效的混响混合量（`0.0..=0.85`）。
pub(crate) fn effective_reverb(space: Space) -> f32 {
    if space.reverb_mix.is_finite() && space.reverb_mix > 0.0 {
        space.reverb_mix.clamp(0.0, 0.85)
    } else if space.room {
        ROOM_REVERB_DEFAULT
    } else {
        0.0
    }
}

/// 将去相关早期反射与二次反馈尾音叠加到单耳缓冲。
fn add_echoes(out: &mut [f32], wet: &[f32], rate: u32, taps: &[(f32, f32); 4], scale: f32) {
    for &(delay, base_gain) in taps {
        let shift = (delay * rate as f32) as usize;
        if shift == 0 {
            continue;
        }
        let g1 = base_gain * scale;
        let g2 = base_gain * base_gain * scale * 0.7;
        for (pass, g) in [(1usize, g1), (3usize, g2)] {
            let offset = shift.saturating_mul(pass);
            if offset >= out.len() {
                continue;
            }
            for (o, w) in out.iter_mut().skip(offset).zip(wet) {
                *o += *w * g;
            }
        }
    }
}

/// 把已经过空气吸收与环境低通的单声道信号渲染为双耳交织双声道采样（`[L0, R0, ...]`）。
pub fn render(dry: &[f32], rate: u32, volume: f32, space: Space) -> Vec<f32> {
    if dry.is_empty() || rate == 0 {
        return Vec::new();
    }
    let vol = if volume.is_finite() { volume } else { 0.0 };
    let rev_mix = effective_reverb(space);

    let dir_finite = space.dir.iter().all(|v| v.is_finite());
    let norm = if space.positioned && dir_finite {
        let len = space.dir[0].hypot(space.dir[1]).hypot(space.dir[2]);
        if len.is_finite() && len > 1e-6 {
            Some([space.dir[0] / len, space.dir[1] / len, space.dir[2] / len])
        } else {
            None
        }
    } else {
        None
    };

    let mut mono = dry.to_vec();
    let (eff_right, delay_l, delay_r) = if let Some([right, up, front]) = norm {
        let spread = if space.spread.is_finite() {
            space.spread.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let focus = 1.0 - spread;
        apply_spectral_cues(&mut mono, rate, up, front, focus);
        let eff_right = right * focus;
        let delay = itd_seconds(eff_right.abs()) * rate as f32;
        if eff_right > 0.0 {
            // 声源在右侧：右耳先到，左耳延迟。
            (eff_right, delay, 0.0)
        } else if eff_right < 0.0 {
            // 声源在左侧：左耳先到，右耳延迟。
            (eff_right, 0.0, delay)
        } else {
            (0.0, 0.0, 0.0)
        }
    } else {
        (0.0, 0.0, 0.0)
    };

    let pad = delay_l.max(delay_r).ceil().max(0.0) as usize;
    let core_len = mono.len() + pad;
    let tail_len = if rev_mix > 0.0 {
        (TAIL_SEC * rate as f32) as usize
    } else {
        0
    };
    let total_len = core_len + tail_len;

    let mut left = vec![0.0f32; total_len];
    let mut right_buf = vec![0.0f32; total_len];
    for i in 0..core_len {
        left[i] = sample_delayed(&mono, i, delay_l);
        right_buf[i] = sample_delayed(&mono, i, delay_r);
    }

    // 对侧耳头影高频衰减与宽带强度差（ILD）。
    let side = eff_right.abs().clamp(0.0, 1.0);
    if side > 1e-4 {
        let cutoff = SHADOW_HIGH_HZ * (SHADOW_LOW_HZ / SHADOW_HIGH_HZ).powf(side);
        let far_gain = 1.0 - MAX_ILD_ATTEN * side;
        let far = if eff_right > 0.0 {
            &mut left[..core_len]
        } else {
            &mut right_buf[..core_len]
        };
        low_pass(far, rate, cutoff);
        for s in far.iter_mut() {
            *s *= far_gain;
        }
    }

    // 使用错开抽头为左右耳叠加去相关空间反射，避免混响堆积在正中。
    if rev_mix > 0.0 {
        let mut wet = mono;
        low_pass(&mut wet, rate, REVERB_LP_HZ);
        let scale = rev_mix * 1.25;
        add_echoes(&mut left, &wet, rate, &ECHOES_L, scale);
        add_echoes(&mut right_buf, &wet, rate, &ECHOES_R, scale);
    }

    let mut out = Vec::with_capacity(total_len * 2);
    for (l, r) in left.into_iter().zip(right_buf) {
        out.push(if l.is_finite() { l * vol } else { 0.0 });
        out.push(if r.is_finite() { r * vol } else { 0.0 });
    }
    out
}
