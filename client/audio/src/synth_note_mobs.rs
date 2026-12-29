//! 音符盒生物头颅特征叫声合成：9 种原创程序化声效，接入统一 3D 距离衰减与双耳空间渲染。

use crate::synth_dsp::{add_grains, add_modal, add_tone, finish, len_of, Biquad, Rng, RATE};
use std::f32::consts::TAU;

/// 全部 9 种生物头颅叫声短键名。
pub const MOB_VOICE_KEYS: [&str; 9] = [
    "mob_warden",
    "mob_sentinel",
    "mob_wanderer",
    "mob_shocker",
    "mob_blinker",
    "mob_crawler",
    "mob_glider",
    "mob_villager",
    "mob_generic",
];

/// 根据 `mob_*` 短键名合成对应的原创生物特征叫声。
pub(crate) fn mob_call(key: &str) -> Vec<f32> {
    let seed = key.bytes().fold(0x517c_c1b7u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    }) | 1;
    let mut rng = Rng::new(seed);
    match key {
        "mob_warden" => warden(&mut rng),
        "mob_sentinel" => sentinel(),
        "mob_wanderer" => wanderer(&mut rng),
        "mob_shocker" => shocker(&mut rng),
        "mob_blinker" => blinker(),
        "mob_crawler" => crawler(&mut rng),
        "mob_glider" => glider(&mut rng),
        "mob_villager" => villager(),
        _ => generic(&mut rng),
    }
}

/// 界核守卫：深沉共振低吼与空腔回响。
fn warden(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.95)];
    add_modal(
        &mut out,
        0,
        0.72,
        &[68.0, 102.0, 154.0, 212.0],
        &[1.0, 0.7, 0.4, 0.2],
        &[0.48, 0.36, 0.24, 0.14],
        0.018,
        -0.12,
    );
    add_grains(&mut out, 18, 18.0, 38.0, 120.0, 480.0, 0.35, rng);
    finish(&mut out, 0.02, 0.22, 0.62);
    out
}

/// 裂隙哨卫：金属长鸣哨音与缓慢颤动。
fn sentinel() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.68)];
    add_modal(
        &mut out,
        0,
        0.65,
        &[320.0, 488.0, 775.0, 1140.0],
        &[0.9, 0.65, 0.45, 0.22],
        &[0.32, 0.25, 0.18, 0.10],
        0.009,
        0.16,
    );
    finish(&mut out, 0.01, 0.16, 0.56);
    out
}

/// 游荡者：沙哑喉音下行呼唤。
fn wanderer(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.58)];
    add_tone(&mut out, 0, 0.78, 215.0, 112.0, 0.26, 0.38);
    add_grains(&mut out, 14, 10.0, 24.0, 280.0, 880.0, 0.32, rng);
    finish(&mut out, 0.01, 0.12, 0.55);
    out
}

/// 电击者：高频脉冲电弧颤音。
fn shocker(rng: &mut Rng) -> Vec<f32> {
    let n = len_of(0.42);
    let mut out = vec![0.0; n];
    let mut bp = Biquad::bandpass(1900.0, 1.4);
    let mut phase = 0.0f32;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let f = 460.0 + 240.0 * (TAU * 28.0 * t).sin();
        phase += TAU * f / RATE as f32;
        let env = (1.0 - t / 0.42).max(0.0).powf(0.8);
        *s = (phase.sin() * 0.55 + bp.step(rng.noise()) * 0.65) * env;
    }
    finish(&mut out, 0.004, 0.08, 0.52);
    out
}

/// 闪烁者：短促双段反相滑调。
fn blinker() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.44)];
    add_tone(&mut out, 0, 0.72, 680.0, 310.0, 0.09, 0.22);
    add_tone(&mut out, len_of(0.14), 0.68, 420.0, 890.0, 0.11, 0.18);
    finish(&mut out, 0.004, 0.08, 0.52);
    out
}

/// 爬行者：甲壳摩擦颗粒嘶声。
fn crawler(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.46)];
    add_grains(&mut out, 28, 8.0, 20.0, 1100.0, 3800.0, 0.68, rng);
    add_tone(&mut out, 0, 0.35, 190.0, 130.0, 0.12, 0.28);
    finish(&mut out, 0.006, 0.09, 0.52);
    out
}

/// 滑翔者：高空尖锐俯冲鸣叫。
fn glider(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.55)];
    add_tone(&mut out, 0, 0.78, 1280.0, 620.0, 0.19, 0.22);
    add_grains(&mut out, 10, 8.0, 18.0, 1400.0, 3200.0, 0.24, rng);
    finish(&mut out, 0.005, 0.10, 0.50);
    out
}

/// 聚落村民：温和双共振峰哼鸣。
fn villager() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.40)];
    let mut bp1 = Biquad::bandpass(420.0, 3.2);
    let mut bp2 = Biquad::bandpass(920.0, 3.0);
    let mut phase = 0.0f32;
    let n = out.len();
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let u = i as f32 / n as f32;
        phase += TAU * (168.0 - 22.0 * u) / RATE as f32;
        let glottal = (phase / TAU).fract() * 2.0 - 1.0;
        let env = (t / 0.024).min(1.0) * (1.0 - u).powf(0.9);
        *s = (bp1.step(glottal) * 0.7 + bp2.step(glottal) * 0.4) * env;
    }
    finish(&mut out, 0.008, 0.08, 0.54);
    out
}

/// 通用生物头颅：低中频骨鸣。
fn generic(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.42)];
    add_tone(&mut out, 0, 0.70, 290.0, 175.0, 0.16, 0.25);
    add_grains(&mut out, 10, 10.0, 22.0, 500.0, 1600.0, 0.28, rng);
    finish(&mut out, 0.005, 0.09, 0.52);
    out
}
