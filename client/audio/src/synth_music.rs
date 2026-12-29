//! 100% 原创程序化背景配乐乐句合成器：为 11 种情绪生成柔和的和弦铺底与五声/调式琶音。

use crate::synth_dsp::{finish, len_of, Biquad, RATE};
use std::f32::consts::TAU;

struct PhraseSpec {
    secs: f32,
    notes: &'static [f32],
    pad_hz: &'static [f32],
    cutoff_hz: f32,
    pulse_hz: f32,
    peak: f32,
}

fn spec_for(mood: &str) -> PhraseSpec {
    match mood {
        "menu" => PhraseSpec {
            secs: 6.0,
            notes: &[261.63, 329.63, 392.0, 493.88, 392.0, 329.63],
            pad_hz: &[130.81, 196.0, 261.63],
            cutoff_hz: 1_200.0,
            pulse_hz: 0.25,
            peak: 0.34,
        },
        "night" => PhraseSpec {
            secs: 5.0,
            notes: &[220.0, 261.63, 329.63, 392.0, 293.66],
            pad_hz: &[110.0, 164.81],
            cutoff_hz: 780.0,
            pulse_hz: 0.2,
            peak: 0.28,
        },
        "tundra" => PhraseSpec {
            secs: 5.0,
            notes: &[392.0, 440.0, 587.33, 659.25, 523.25],
            pad_hz: &[196.0, 293.66],
            cutoff_hz: 1_600.0,
            pulse_hz: 0.3,
            peak: 0.28,
        },
        "desert" => PhraseSpec {
            secs: 5.0,
            notes: &[293.66, 311.13, 440.0, 466.16, 349.23],
            pad_hz: &[146.83, 220.0],
            cutoff_hz: 1_050.0,
            pulse_hz: 0.28,
            peak: 0.28,
        },
        "forest" => PhraseSpec {
            secs: 5.0,
            notes: &[261.63, 293.66, 329.63, 392.0, 440.0, 329.63],
            pad_hz: &[130.81, 196.0],
            cutoff_hz: 1_350.0,
            pulse_hz: 0.24,
            peak: 0.30,
        },
        "wetland" => PhraseSpec {
            secs: 5.0,
            notes: &[196.0, 246.94, 293.66, 369.99, 293.66],
            pad_hz: &[98.0, 146.83],
            cutoff_hz: 900.0,
            pulse_hz: 0.22,
            peak: 0.28,
        },
        "underwater" => PhraseSpec {
            secs: 5.5,
            notes: &[174.61, 220.0, 261.63, 329.63],
            pad_hz: &[87.31, 130.81],
            cutoff_hz: 520.0,
            pulse_hz: 0.18,
            peak: 0.30,
        },
        "cinder_rift" => PhraseSpec {
            secs: 5.0,
            notes: &[146.83, 155.56, 220.0, 233.08, 174.61],
            pad_hz: &[73.42, 110.0],
            cutoff_hz: 680.0,
            pulse_hz: 0.45,
            peak: 0.34,
        },
        "end_realm" => PhraseSpec {
            secs: 5.5,
            notes: &[246.94, 293.66, 349.23, 440.0, 523.25],
            pad_hz: &[123.47, 185.0, 233.08],
            cutoff_hz: 980.0,
            pulse_hz: 0.16,
            peak: 0.30,
        },
        "boss" => PhraseSpec {
            secs: 4.0,
            notes: &[110.0, 130.81, 146.83, 155.56, 146.83, 130.81, 110.0, 98.0],
            pad_hz: &[55.0, 82.41, 110.0],
            cutoff_hz: 1_500.0,
            pulse_hz: 2.0,
            peak: 0.40,
        },
        _ => PhraseSpec {
            secs: 5.0,
            notes: &[261.63, 329.63, 392.0, 440.0, 392.0],
            pad_hz: &[130.81, 196.0],
            cutoff_hz: 1_250.0,
            pulse_hz: 0.22,
            peak: 0.30,
        },
    }
}

/// 按情绪短键（如 `day`、`tundra`、`boss`）合成一段完整淡入淡出的原创乐句。
pub(crate) fn music(mood: &str) -> Vec<f32> {
    let spec = spec_for(mood);
    let n = len_of(spec.secs);
    let mut out = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(spec.cutoff_hz, 0.72);
    let pad_gain = 0.22 / spec.pad_hz.len().max(1) as f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let swell = 0.78 + 0.22 * (TAU * spec.pulse_hz * t).sin();
        let mut pad = 0.0f32;
        for (k, &hz) in spec.pad_hz.iter().enumerate() {
            let detune = 1.0 + (k as f32 - 1.0) * 0.0025;
            pad += (TAU * hz * detune * t).sin() + 0.25 * (TAU * hz * 2.0 * t).sin();
        }
        *sample = lp.step(pad * pad_gain * swell);
    }
    let step = n / spec.notes.len().max(1);
    for (idx, &hz) in spec.notes.iter().enumerate() {
        let start = idx * step;
        let span = (step * 2).min(n.saturating_sub(start));
        let mut phase = 0.0f32;
        for j in 0..span {
            let t = j as f32 / RATE as f32;
            let atk = 1.0 - (-t / 0.06).exp();
            let dec = (-t / 0.85).exp();
            let vib = 1.0 + 0.002 * (TAU * 4.5 * t).sin();
            phase += TAU * hz * vib / RATE as f32;
            let voice = phase.sin() + 0.22 * (2.0 * phase).sin() + 0.08 * (3.0 * phase).sin();
            out[start + j] += voice * atk * dec * 0.22;
        }
    }
    let fade = (spec.secs * 0.22).clamp(0.4, 1.2);
    finish(&mut out, fade, fade, spec.peak);
    out
}
