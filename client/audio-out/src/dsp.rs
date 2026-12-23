//! 播放前对单声道采样做的处理：空气吸收、低通、室内短混响、声像及多声道分发。

use crate::layout::SpeakerLayout;
use crate::{binaural, surround};
use mw_audio::{Space, SpatialMode};

/// 混响的几路回声：`(延迟秒, 音量)`。延迟互不成倍数，避免金属味。
const ECHOES: [(f32, f32); 4] = [(0.029, 0.28), (0.047, 0.21), (0.073, 0.15), (0.109, 0.10)];
/// 混响尾巴的长度（秒）。
const TAIL: f32 = 0.35;
/// 回声的高频比原声暗。
const ECHO_HZ: f32 = 2_500.0;

/// 一阶低通，原地处理。
pub(crate) fn low_pass(samples: &mut [f32], rate: u32, cutoff: f32) {
    if rate == 0 || !cutoff.is_finite() || cutoff <= 0.0 {
        return;
    }
    let a = (1.0 - (-std::f32::consts::TAU * cutoff / rate as f32).exp()).clamp(0.0, 1.0);
    let mut low = 0.0;
    for s in samples {
        let x = if s.is_finite() { *s } else { 0.0 };
        low += a * (x - low);
        *s = low;
    }
}

/// 一阶高频搁架滤波器：`gain < 1.0` 压暗高频，`gain > 1.0` 温和抬升高频。
pub(crate) fn high_shelf(samples: &mut [f32], rate: u32, cutoff: f32, gain: f32) {
    if rate == 0 || !cutoff.is_finite() || cutoff <= 0.0 || !gain.is_finite() {
        return;
    }
    let a = (1.0 - (-std::f32::consts::TAU * cutoff / rate as f32).exp()).clamp(0.0, 1.0);
    let delta = gain - 1.0;
    let mut low = 0.0;
    for s in samples {
        let x = if s.is_finite() { *s } else { 0.0 };
        low += a * (x - low);
        *s = x + delta * (x - low);
    }
}

/// 对原信号叠加经典室内短混响尾巴。
fn add_classic_room(out: &mut Vec<f32>, rate: u32) {
    let mut wet = out.clone();
    low_pass(&mut wet, rate, ECHO_HZ);
    out.resize(out.len() + (TAIL * rate as f32) as usize, 0.0);
    for (delay, gain) in ECHOES {
        let shift = (delay * rate as f32) as usize;
        if shift == 0 {
            continue;
        }
        // 每路回声再反复一次，尾巴衰减得更自然。
        for (pass, g) in [(1, gain), (3, gain * gain)] {
            for (o, w) in out.iter_mut().skip(shift * pass).zip(&wet) {
                *o += w * g;
            }
        }
    }
}

/// 按空间效果处理一段采样（保留经典单声道基线路径）。
#[cfg(test)]
pub(crate) fn apply(dry: &[f32], rate: u32, space: Space) -> Vec<f32> {
    let mut out = dry.to_vec();
    if let Some(hz) = space.cutoff_hz {
        // 过两遍，闷得明显一些。
        low_pass(&mut out, rate, hz);
        low_pass(&mut out, rate, hz);
    }
    if space.room {
        add_classic_room(&mut out, rate);
    }
    out
}

/// 统一预滤波：空气高频吸收（一阶）与环境遮挡低通（二阶）。
fn pre_filter(dry: &[f32], rate: u32, space: Space) -> Vec<f32> {
    let mut out = dry.to_vec();
    if let Some(hz) = space.air_absorption_hz {
        low_pass(&mut out, rate, hz);
    }
    if let Some(hz) = space.cutoff_hz {
        low_pass(&mut out, rate, hz);
        low_pass(&mut out, rate, hz);
    }
    out
}

/// 将双声道交织缓冲等权混缩为单声道。
fn downmix_stereo_to_mono(stereo_samples: &[f32]) -> Vec<f32> {
    stereo_samples
        .chunks_exact(2)
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect()
}

/// 等功率声像：居中时左右都等于 `volume`。
pub(crate) fn stereo(volume: f32, pan: f32) -> [f32; 2] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    let k = volume * std::f32::consts::SQRT_2;
    [k * angle.cos(), k * angle.sin()]
}

/// 统一渲染入口：先执行空气吸收与环境低通，再按布局与模式分发到双耳、环绕或经典立体声路径。
///
/// 返回 `(输出声道数, 交织采样缓冲)`；在 [`SpeakerLayout::Mono`] 下会安全混缩为单声道，避免丢失右声道。
pub fn render_for_layout(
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
    let mut filtered = pre_filter(dry, rate, space);
    match layout.resolve_mode(space.mode) {
        SpatialMode::Binaural => {
            let rendered = binaural::render(&filtered, rate, vol, space);
            if layout == SpeakerLayout::Mono {
                (1, downmix_stereo_to_mono(&rendered))
            } else {
                (2, rendered)
            }
        }
        SpatialMode::Surround => surround::render(&filtered, rate, vol, space, layout),
        SpatialMode::Stereo | SpatialMode::Auto => {
            if space.room {
                add_classic_room(&mut filtered, rate);
            }
            if layout == SpeakerLayout::Mono {
                let mono = filtered.into_iter().map(|s| s * vol).collect();
                (1, mono)
            } else {
                let [l, r] = stereo(vol, space.pan);
                let mut out = Vec::with_capacity(filtered.len() * 2);
                for s in filtered {
                    out.push(s * l);
                    out.push(s * r);
                }
                (2, out)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn energy(x: &[f32]) -> f32 {
        x.iter().map(|s| s * s).sum()
    }

    #[test]
    fn muffling_removes_highs_and_room_adds_a_tail() {
        let buzz: Vec<f32> = (0..4410)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let muffled = Space {
            cutoff_hz: Some(800.0),
            ..Space::default()
        };
        assert!(energy(&apply(&buzz, 44_100, muffled)) < energy(&buzz) * 0.01);
        let room = Space {
            room: true,
            ..Space::default()
        };
        let wet = apply(&[1.0; 100], 44_100, room);
        assert!(wet.len() > 100 && energy(&wet[100..]) > 0.0);
        assert_eq!(apply(&buzz, 44_100, Space::default()), buzz);
    }

    #[test]
    fn panning_keeps_the_centre_at_full_volume() {
        let [l, r] = stereo(0.5, 0.0);
        assert!((l - 0.5).abs() < 1e-4 && (r - 0.5).abs() < 1e-4);
        let [l, r] = stereo(0.5, 0.8);
        assert!(r > l);
    }
}
