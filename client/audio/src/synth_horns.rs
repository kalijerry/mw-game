//! 8 种原创远程号角合成器：温暖铜管泛音、气息起音与山谷余韵。

use crate::synth_dsp::{finish, len_of, Biquad, Rng, RATE};
use std::f32::consts::TAU;

fn motif(slug: &str) -> (&'static [(f32, f32, f32)], f32, f32) {
    // 每项：(起始秒, 频率 Hz, 持续秒)；后两项：低通截止、泛音亮度
    match slug {
        "dawn_call" => (&[(0.0, 261.63, 0.7), (0.55, 392.0, 1.35)], 1_850.0, 0.45),
        "peak_echo" => (&[(0.0, 329.63, 0.8), (0.7, 440.0, 1.5)], 1_650.0, 0.36),
        "tide_song" => (&[(0.0, 196.0, 1.1), (0.95, 246.94, 1.3)], 1_200.0, 0.32),
        "hearth_rally" => (
            &[(0.0, 261.63, 0.45), (0.4, 329.63, 0.45), (0.8, 392.0, 1.1)],
            2_000.0,
            0.48,
        ),
        "gale_signal" => (
            &[
                (0.0, 440.0, 0.25),
                (0.28, 523.25, 0.25),
                (0.56, 440.0, 0.25),
                (0.84, 587.33, 0.85),
            ],
            2_300.0,
            0.42,
        ),
        "amber_dusk" => (&[(0.0, 349.23, 0.85), (0.75, 277.18, 1.35)], 1_400.0, 0.35),
        "canyon_roar" => (&[(0.0, 130.81, 1.65), (0.5, 196.0, 1.45)], 920.0, 0.56),
        "star_beacon" => (
            &[
                (0.0, 392.0, 0.45),
                (0.42, 493.88, 0.45),
                (0.84, 587.33, 1.25),
            ],
            2_400.0,
            0.40,
        ),
        _ => (&[(0.0, 261.63, 1.2)], 1_700.0, 0.40),
    }
}

/// 合成指定号角音效。
pub(crate) fn horn_call(slug: &str, rng: &mut Rng) -> Vec<f32> {
    let (notes, cutoff, brightness) = motif(slug);
    let end_s = notes
        .iter()
        .map(|&(start, _, dur)| start + dur)
        .fold(1.8f32, f32::max)
        + 0.45;
    let mut out = vec![0.0f32; len_of(end_s)];
    let mut lp = Biquad::lowpass(cutoff, 0.8);
    let mut breath = Biquad::bandpass(1_100.0, 1.4);
    for &(start_s, freq, dur_s) in notes {
        let start = len_of(start_s);
        let span = len_of(dur_s).min(out.len().saturating_sub(start));
        let mut phase = 0.0f32;
        for j in 0..span {
            let t = j as f32 / RATE as f32;
            let u = j as f32 / span.max(1) as f32;
            let atk = 1.0 - (-t / 0.055).exp();
            let rel = (1.0 - u).powf(0.85);
            let vib = 1.0 + 0.0045 * (TAU * 5.2 * t).sin();
            phase += TAU * freq * vib / RATE as f32;
            let brass = phase.sin()
                + brightness * (2.0 * phase).sin()
                + brightness * 0.55 * (3.0 * phase).sin()
                + brightness * 0.25 * (4.0 * phase).sin();
            let air = breath.step(rng.noise()) * 0.09 * (-t / 0.14).exp();
            out[start + j] += (brass + air) * atk * rel * 0.52;
        }
    }
    for s in &mut out {
        *s = lp.step(*s);
    }
    // 叠加轻柔的山谷回声延迟，体现远距离号角空间感。
    let delay = len_of(0.32);
    for i in delay..out.len() {
        out[i] += out[i - delay] * 0.22;
    }
    finish(&mut out, 0.015, 0.28, 0.58);
    out
}
