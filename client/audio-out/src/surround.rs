//! 360° 恒功率多声道环绕解码：支持 4.0 / 5.1 / 7.1 标准声道序、近场与头顶扩散、
//! 独立低通 LFE（.1）通道、去相关多声道反射，并在单/双声道设备上平滑降级。

use crate::binaural::effective_reverb;
use crate::dsp::{low_pass, stereo};
use crate::layout::SpeakerLayout;
use mw_audio::Space;

/// 低频效果（LFE）通道截止频率（赫兹）。
const LFE_HZ: f32 = 120.0;
/// 低频效果（LFE）通道混合系数。
const LFE_GAIN: f32 = 0.25;
/// 环绕混响尾音长度（秒）。
const TAIL_SEC: f32 = 0.38;
/// 环绕混响湿声低通截止频率（赫兹）。
const REVERB_LP_HZ: f32 = 2_600.0;

/// 4.0/5.1/7.1 布局主声道顺时针角度环：`(声道索引, 方位角°)`。
const QUAD_RING: [(usize, f32); 4] = [(1, 45.0), (3, 135.0), (2, 225.0), (0, 315.0)];
const SURROUND51_RING: [(usize, f32); 5] =
    [(2, 0.0), (1, 30.0), (5, 110.0), (4, 250.0), (0, 330.0)];
const SURROUND71_RING: [(usize, f32); 7] = [
    (2, 0.0),
    (1, 30.0),
    (7, 90.0),
    (5, 140.0),
    (4, 220.0),
    (6, 270.0),
    (0, 330.0),
];

/// 各主声道的去相关反射抽头表（秒），每路取两组互不成倍数的延迟。
const SURROUND_TAPS: [[(f32, f32); 2]; 8] = [
    [(0.023, 0.30), (0.067, 0.16)],
    [(0.029, 0.29), (0.071, 0.15)],
    [(0.037, 0.24), (0.083, 0.13)],
    [(0.0, 0.0), (0.0, 0.0)],
    [(0.041, 0.27), (0.097, 0.14)],
    [(0.047, 0.26), (0.103, 0.14)],
    [(0.053, 0.25), (0.109, 0.13)],
    [(0.059, 0.25), (0.113, 0.13)],
];

fn clamp_unit_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

/// 计算给定方向与扩散度下的各声道恒功率增益向量（不含 LFE 通道，LFE 位恒为 `0.0`）。
///
/// 对 `Quad`/`Surround51`/`Surround71`，所有主声道增益平方和恒等于 `1.0`。
pub fn speaker_gains(dir: [f32; 3], spread: f32, layout: SpeakerLayout) -> Vec<f32> {
    let mut gains = vec![0.0f32; layout.channel_count() as usize];
    let base_spread = clamp_unit_or(spread, 1.0);
    let ring: &[(usize, f32)] = match layout {
        SpeakerLayout::Mono => {
            gains[0] = 1.0;
            return gains;
        }
        SpeakerLayout::Stereo => {
            let right = if dir[0].is_finite() { dir[0] } else { 0.0 };
            let pan = (right * (1.0 - base_spread)).clamp(-1.0, 1.0);
            let [l, r] = stereo(std::f32::consts::FRAC_1_SQRT_2, pan);
            gains[0] = l;
            gains[1] = r;
            return gains;
        }
        SpeakerLayout::Quad => &QUAD_RING,
        SpeakerLayout::Surround51 => &SURROUND51_RING,
        SpeakerLayout::Surround71 => &SURROUND71_RING,
    };

    let main_n = ring.len() as f32;
    let finite_dir = dir.iter().all(|v| v.is_finite());
    let len = if finite_dir {
        dir[0].hypot(dir[1]).hypot(dir[2])
    } else {
        0.0
    };

    let (eff_spread, az_deg) = if !finite_dir || !len.is_finite() || len <= 1e-6 {
        (1.0, 0.0)
    } else {
        let (r, u, f) = (dir[0] / len, dir[1] / len, dir[2] / len);
        let overhead = u.abs().clamp(0.0, 1.0);
        let eff = (base_spread + overhead * overhead * (1.0 - base_spread)).clamp(0.0, 1.0);
        if r.hypot(f) <= 1e-6 {
            (1.0, 0.0)
        } else {
            (eff, r.atan2(f).to_degrees().rem_euclid(360.0))
        }
    };

    assign_ring_pair(&mut gains, ring, az_deg);
    for &(idx, _) in ring {
        let g = gains[idx];
        gains[idx] = ((1.0 - eff_spread) * g * g + eff_spread / main_n).sqrt();
    }
    gains
}

/// 在顺时针排序的扬声器环上按相邻一对做恒功率余弦/正弦分配。
fn assign_ring_pair(gains: &mut [f32], ring: &[(usize, f32)], az_deg: f32) {
    let n = ring.len();
    for i in 0..n {
        let (ch0, a0) = ring[i];
        let (ch1, raw_a1) = ring[(i + 1) % n];
        let a1 = if i + 1 == n { raw_a1 + 360.0 } else { raw_a1 };
        let az = if i + 1 == n && az_deg < a0 {
            az_deg + 360.0
        } else {
            az_deg
        };
        if az >= a0 && az <= a1 {
            let t = ((az - a0) / (a1 - a0).max(1e-4)).clamp(0.0, 1.0);
            let angle = t * std::f32::consts::FRAC_PI_2;
            gains[ch0] = angle.cos();
            gains[ch1] = angle.sin();
            return;
        }
    }
    gains[ring[0].0] = 1.0;
}

/// 在交织多声道输出中叠加去相关早期反射（跳过 LFE 声道）。
fn add_surround_reverb(
    out: &mut [f32],
    channels: usize,
    wet: &[f32],
    rate: u32,
    lfe_idx: Option<usize>,
    scale: f32,
) {
    let total_frames = out.len() / channels;
    for ch in 0..channels {
        if Some(ch) == lfe_idx {
            continue;
        }
        for (delay, gain) in SURROUND_TAPS[ch % SURROUND_TAPS.len()] {
            let shift = (delay * rate as f32) as usize;
            if shift == 0 || shift >= total_frames {
                continue;
            }
            let g = gain * scale;
            for (frame, &w) in (shift..total_frames).zip(wet) {
                out[frame * channels + ch] += w * g;
            }
        }
    }
}

/// 把已经过空气吸收与环境低通的单声道信号渲染为指定布局的交织多声道采样。
pub fn render(
    dry: &[f32],
    rate: u32,
    volume: f32,
    space: Space,
    layout: SpeakerLayout,
) -> (u16, Vec<f32>) {
    let vol = if volume.is_finite() { volume } else { 0.0 };
    if dry.is_empty() || rate == 0 {
        return (layout.channel_count(), Vec::new());
    }

    let channels = layout.channel_count() as usize;
    let (gains, gain_scale) = match layout {
        SpeakerLayout::Mono => (vec![1.0f32], vol),
        SpeakerLayout::Stereo => {
            let spread = clamp_unit_or(space.spread, 1.0);
            let pan = if space.positioned && space.dir[0].is_finite() {
                (space.dir[0] * (1.0 - spread)).clamp(-1.0, 1.0)
            } else {
                space.pan.clamp(-1.0, 1.0)
            };
            (stereo(1.0, pan).to_vec(), vol)
        }
        _ => {
            let g = if space.positioned {
                speaker_gains(space.dir, space.spread, layout)
            } else {
                speaker_gains([0.0, 0.0, 1.0], 1.0, layout)
            };
            (g, vol)
        }
    };
    let lfe_idx = matches!(
        layout,
        SpeakerLayout::Surround51 | SpeakerLayout::Surround71
    )
    .then_some(3usize);

    let rev_mix = effective_reverb(space);
    let tail = if rev_mix > 0.0 {
        (TAIL_SEC * rate as f32) as usize
    } else {
        0
    };
    let mut out = vec![0.0f32; (dry.len() + tail) * channels];

    for (frame, &s) in dry.iter().enumerate() {
        let v = if s.is_finite() { s * gain_scale } else { 0.0 };
        let base = frame * channels;
        for (ch, &g) in gains.iter().enumerate() {
            out[base + ch] = v * g;
        }
    }

    if let Some(idx) = lfe_idx {
        let mut lfe = dry.to_vec();
        low_pass(&mut lfe, rate, LFE_HZ);
        low_pass(&mut lfe, rate, LFE_HZ);
        let lfe_scale = LFE_GAIN * vol;
        for (frame, &s) in lfe.iter().enumerate() {
            if s.is_finite() {
                out[frame * channels + idx] = s * lfe_scale;
            }
        }
    }

    if rev_mix > 0.0 {
        let mut wet = dry.to_vec();
        low_pass(&mut wet, rate, REVERB_LP_HZ);
        let main_n = (channels - usize::from(lfe_idx.is_some())).max(1) as f32;
        let scale = rev_mix * vol * 1.1 / main_n.sqrt();
        add_surround_reverb(&mut out, channels, &wet, rate, lfe_idx, scale);
    }

    (layout.channel_count(), out)
}
