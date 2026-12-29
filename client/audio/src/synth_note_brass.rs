//! 音符盒原创程序合成器（续）：牛铃、低音长管、芯片电子、班卓、电钢与 4 档氧化铜号角。

use crate::synth_dsp::{add_modal, finish, len_of, Biquad, Rng, RATE};
use crate::synth_note::FSHARP4;
use std::f32::consts::TAU;

/// 牛铃：双非谐方感泛音敲击。
pub(crate) fn cow_bell() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.24)];
    add_modal(
        &mut out,
        0,
        0.72,
        &[540.0, 805.0, 1345.0],
        &[0.9, 1.0, 0.35],
        &[0.08, 0.075, 0.032],
        0.0025,
        0.0,
    );
    finish(&mut out, 0.001, 0.04, 0.56);
    out
}

/// 低音长管：F#2 持续吹管与强烈共振峰嗡鸣。
pub(crate) fn didgeridoo(rng: &mut Rng) -> Vec<f32> {
    let f = FSHARP4 * 0.25;
    let n = len_of(0.62);
    let mut out = vec![0.0; n];
    let mut bp = Biquad::bandpass(290.0, 3.0);
    let mut phase = 0.0f32;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let u = i as f32 / n as f32;
        let mod_w = 1.0 + 0.012 * (TAU * 3.8 * t).sin();
        phase += TAU * f * mod_w / RATE as f32;
        let saw = (phase / TAU).fract() * 2.0 - 1.0;
        let env = (t / 0.028).min(1.0) * (1.0 - u).powf(0.5);
        *s = (phase.sin() * 0.65 + bp.step(saw + rng.noise() * 0.12) * 0.85) * env;
    }
    finish(&mut out, 0.008, 0.10, 0.58);
    out
}

/// 芯片电子：清脆方波脉冲领奏。
pub(crate) fn bit_lead() -> Vec<f32> {
    let n = len_of(0.38);
    let mut out = vec![0.0; n];
    let mut phase = 0.0f32;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        phase += TAU * FSHARP4 / RATE as f32;
        let sq = if phase.sin() >= 0.0 { 0.85 } else { -0.85 };
        let env = (t / 0.004).min(1.0) * (-t / 0.20).exp();
        *s = (sq * 0.72 + (phase * 0.5).sin() * 0.28) * env;
    }
    finish(&mut out, 0.002, 0.05, 0.46);
    out
}

/// 班卓：高频明快鼻音弹拨，强三次与五次谐波。
pub(crate) fn banjo() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.38)];
    add_modal(
        &mut out,
        0,
        0.74,
        &[
            FSHARP4,
            FSHARP4 * 2.0,
            FSHARP4 * 3.0,
            FSHARP4 * 4.0,
            FSHARP4 * 5.0,
        ],
        &[0.8, 0.75, 0.9, 0.45, 0.35],
        &[0.14, 0.11, 0.085, 0.06, 0.04],
        0.0014,
        0.015,
    );
    finish(&mut out, 0.001, 0.05, 0.56);
    out
}

/// 电钢：清亮合成电钢琴起音与钟感叠加。
pub(crate) fn pling() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.58)];
    let mut phase = 0.0f32;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        phase += TAU * FSHARP4 / RATE as f32;
        let idx = 2.6 * (-t / 0.075).exp() + 0.4;
        let fm = (phase + idx * (2.0 * phase).sin()).sin();
        let env = (t / 0.003).min(1.0) * (-t / 0.24).exp();
        *s = (fm * 0.8 + (phase * 3.0).sin() * 0.18 * (-t / 0.06).exp()) * env;
    }
    finish(&mut out, 0.002, 0.09, 0.54);
    out
}

/// 铜号角：随 0（未氧化）..=3（完全氧化）呈现截然不同的明亮程度、起音速度与铜锈拍频。
pub(crate) fn copper_horn(stage: u8) -> Vec<f32> {
    let (f, atk_s, cutoff_hz, detune, sag, len_s, bright) = match stage {
        0 => (FSHARP4 * 0.5, 0.018, 3200.0, 0.0008, 0.0, 0.72, 1.0_f32),
        1 => (FSHARP4 * 0.5, 0.035, 1400.0, 0.0028, -0.008, 0.76, 0.62),
        2 => (FSHARP4 * 0.5, 0.055, 720.0, 0.0062, -0.018, 0.82, 0.34),
        _ => (FSHARP4 * 0.5, 0.080, 380.0, 0.0110, -0.030, 0.90, 0.12),
    };
    let n = len_of(len_s);
    let mut out = vec![0.0; n];
    let mut lp = Biquad::lowpass(cutoff_hz, 0.75);
    let mut phase_a = 0.0f32;
    let mut phase_b = 0.0f32;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let u = i as f32 / n as f32;
        let glide = 1.0 + sag * (-t / 0.08).exp();
        let vib = 1.0 + (0.003 + f32::from(stage) * 0.002) * (TAU * 4.5 * t).sin();
        phase_a += TAU * f * glide * vib / RATE as f32;
        phase_b += TAU * f * (1.0 + detune) * glide * vib / RATE as f32;
        let mut brass = phase_a.sin() * 0.65 + phase_b.sin() * 0.35;
        for h in 2..=8u32 {
            let hf = h as f32;
            let amp = 0.85 * bright.powf((hf - 1.0) * 0.85) / hf.powf(0.45);
            brass += amp * (hf * phase_a).sin();
        }
        let env = (t / atk_s).min(1.0) * (1.0 - u).powf(0.75);
        *s = lp.step(brass) * env;
    }
    finish(&mut out, 0.006, 0.14, 0.58);
    out
}
