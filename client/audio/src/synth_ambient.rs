//! 生态音景与细分材质合成器：洞穴回响、水下低通、荒漠风沙、冰面受压咯吱、
//! 冰晶风铃以及冰/浮冰/蓝冰/脆冰、紫晶与铜块的独立物理建模音色。

use crate::synth_dsp::{add_bubble, add_grains, add_modal, add_tone, finish, len_of, Biquad, Rng};
use std::f32::consts::{PI, TAU};

/// 合成五类生态与地形环境音景。
pub(crate) fn ambient(kind: &str, rng: &mut Rng) -> Vec<f32> {
    match kind {
        "cave_echo" => cave_echo(rng),
        "underwater" => underwater(rng),
        "desert_wind" => desert_wind(rng),
        "ice_creak" => ice_creak(rng),
        "ice_chime" => ice_chime(rng),
        _ => cave_echo(rng),
    }
}

fn cave_echo(rng: &mut Rng) -> Vec<f32> {
    let n = len_of(2.6);
    let mut out = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(240.0, 1.1);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / n.max(1) as f32;
        let env = (t * PI).sin();
        *s = lp.step(rng.noise()) * env * 0.45;
    }
    add_modal(
        &mut out,
        len_of(0.35),
        0.38,
        &[118.0, 177.0, 294.0],
        &[1.0, 0.48, 0.25],
        &[0.85, 0.65, 0.45],
        0.008,
        -0.02,
    );
    let delay = len_of(0.55);
    for i in delay..out.len() {
        out[i] += out[i - delay] * 0.34;
    }
    finish(&mut out, 0.12, 0.35, 0.36);
    out
}

fn underwater(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(3.0)];
    let mut lp = Biquad::lowpass(320.0, 0.8);
    for s in &mut out {
        *s = lp.step(rng.noise()) * 0.38;
    }
    for i in 0..4 {
        let off = len_of(0.25 + i as f32 * 0.62);
        add_bubble(&mut out, off, 0.28, rng.range(180.0, 340.0), 6.5, 0.08);
    }
    finish(&mut out, 0.35, 0.45, 0.34);
    out
}

fn desert_wind(rng: &mut Rng) -> Vec<f32> {
    let n = len_of(3.2);
    let mut bp_low = Biquad::bandpass(420.0, 1.3);
    let mut bp_high = Biquad::bandpass(1_900.0, 1.6);
    let mut out = vec![0.0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        let gust = 0.45 + 0.55 * (t * TAU * 1.5).sin().abs();
        let raw = rng.noise();
        *s = (bp_low.step(raw) * 0.55 + bp_high.step(raw) * 0.25) * gust;
    }
    add_grains(&mut out, 28, 12.0, 28.0, 1_500.0, 3_600.0, 0.28, rng);
    finish(&mut out, 0.3, 0.45, 0.36);
    out
}

fn ice_creak(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(1.1)];
    add_tone(&mut out, 0, 0.58, 92.0, 56.0, 0.42, 0.28);
    add_modal(
        &mut out,
        len_of(0.18),
        0.36,
        &[210.0, 336.0, 588.0],
        &[1.0, 0.55, 0.32],
        &[0.32, 0.22, 0.14],
        0.015,
        -0.06,
    );
    add_grains(&mut out, 10, 8.0, 20.0, 520.0, 1_650.0, 0.42, rng);
    finish(&mut out, 0.04, 0.18, 0.42);
    out
}

fn ice_chime(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(1.6)];
    let base = rng.range(1_320.0, 1_760.0);
    for (idx, mul) in [1.0f32, 1.25, 1.5, 2.0].into_iter().enumerate() {
        let f = base * mul;
        let off = len_of(idx as f32 * 0.14);
        add_modal(
            &mut out,
            off,
            0.34,
            &[f, f * 2.01, f * 2.98],
            &[1.0, 0.38, 0.18],
            &[0.65, 0.36, 0.2],
            0.002,
            0.0,
        );
    }
    finish(&mut out, 0.01, 0.32, 0.36);
    out
}

/// 合成 6 种细分材质的脚步/挖掘/破坏/放置音效。
pub(crate) fn fine_surface_sound(action: &str, mat: &str, rng: &mut Rng) -> Vec<f32> {
    let secs = match action {
        "break" => 0.34,
        "place" => 0.18,
        "dig" => 0.20,
        _ => 0.18,
    };
    let mut out = vec![0.0f32; len_of(secs)];
    match mat {
        "packed_ice" => {
            let f0 = rng.range(920.0, 1_180.0);
            add_modal(
                &mut out,
                0,
                0.68,
                &[f0, f0 * 1.9, f0 * 2.85],
                &[1.0, 0.45, 0.22],
                &[0.09, 0.055, 0.03],
                0.003,
                0.02,
            );
            add_grains(&mut out, 14, 7.0, 16.0, 1_400.0, 3_600.0, 0.42, rng);
        }
        "blue_ice" => {
            let f0 = rng.range(680.0, 860.0);
            add_modal(
                &mut out,
                0,
                0.72,
                &[f0, f0 * 1.72, f0 * 2.68],
                &[1.0, 0.56, 0.3],
                &[0.14, 0.09, 0.045],
                0.004,
                0.03,
            );
            add_tone(&mut out, 0, 0.28, 280.0, 150.0, 0.06, 0.12);
        }
        "frosted_ice" => {
            let f0 = rng.range(1_650.0, 2_200.0);
            add_modal(
                &mut out,
                0,
                0.58,
                &[f0, f0 * 2.18, f0 * 3.4],
                &[1.0, 0.48, 0.24],
                &[0.065, 0.04, 0.02],
                0.009,
                0.05,
            );
            let n = if action == "break" { 18 } else { 9 };
            add_grains(&mut out, n, 5.0, 12.0, 2_200.0, 5_200.0, 0.55, rng);
        }
        "ice" => {
            let f0 = rng.range(1_180.0, 1_520.0);
            add_modal(
                &mut out,
                0,
                0.65,
                &[f0, f0 * 2.12, f0 * 3.31],
                &[1.0, 0.46, 0.2],
                &[0.11, 0.06, 0.03],
                0.003,
                0.0,
            );
        }
        "amethyst" => {
            let f0 = rng.range(1_046.5, 1_567.98);
            add_modal(
                &mut out,
                0,
                0.66,
                &[f0, f0 * 1.5, f0 * 2.0, f0 * 3.01],
                &[1.0, 0.55, 0.42, 0.22],
                &[0.24, 0.18, 0.14, 0.08],
                0.0018,
                0.0,
            );
        }
        "copper" => {
            let f0 = rng.range(480.0, 620.0);
            add_modal(
                &mut out,
                0,
                0.72,
                &[f0, f0 * 1.62, f0 * 2.41, f0 * 3.22],
                &[1.0, 0.65, 0.42, 0.25],
                &[0.19, 0.13, 0.085, 0.05],
                0.004,
                0.02,
            );
            add_tone(&mut out, 0, 0.24, 185.0, 110.0, 0.045, 0.15);
        }
        _ => {}
    }
    if action == "break" {
        add_grains(&mut out, 10, 6.0, 15.0, 1_200.0, 3_800.0, 0.32, rng);
    }
    let peak = if action == "break" { 0.52 } else { 0.42 };
    finish(&mut out, 0.002, 0.06, peak);
    out
}
