//! 音符盒原创程序合成器：20 种乐器（含 4 档氧化铜号角）与 9 种生物头颅叫声。
//!
//! 每段基础波形按中心半音 12（F# 基准音区）确定性合成，混音播放时通过 `pitch` 倍率
//! 精确映射到 0..=24 共 25 个十二平均律半音。

use crate::synth_dsp::{add_grains, add_modal, add_tone, finish, len_of, Biquad, Rng, RATE};
use crate::synth_note_brass::{banjo, bit_lead, copper_horn, cow_bell, didgeridoo, pling};
use crate::synth_note_mobs::mob_call;
use std::f32::consts::TAU;

/// 中心音（半音 12）：F#4 = 369.994 Hz。
pub(crate) const FSHARP4: f32 = 369.994;

/// 全部 20 种乐器短键名（供测试与外部校验）。
pub const INSTRUMENT_KEYS: [&str; 20] = [
    "harp",
    "bass",
    "basedrum",
    "snare",
    "hat",
    "bell",
    "flute",
    "chime",
    "guitar",
    "xylophone",
    "iron_xylophone",
    "cow_bell",
    "didgeridoo",
    "bit",
    "banjo",
    "pling",
    "copper_horn_0",
    "copper_horn_1",
    "copper_horn_2",
    "copper_horn_3",
];

/// 按 `note.<tail>` 子键合成对应乐器或生物头颅音频。
pub(crate) fn note(tail: &str) -> Vec<f32> {
    if tail.starts_with("mob_") {
        return mob_call(tail);
    }
    let seed = tail.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    }) | 1;
    let mut rng = Rng::new(seed);
    match tail {
        "harp" => harp(),
        "bass" => bass(),
        "basedrum" => basedrum(&mut rng),
        "snare" => snare(&mut rng),
        "hat" => hat(&mut rng),
        "bell" => bell_tone(),
        "flute" => flute(&mut rng),
        "chime" => chime(),
        "guitar" => guitar(),
        "xylophone" => xylophone(),
        "iron_xylophone" => iron_xylophone(),
        "cow_bell" => cow_bell(),
        "didgeridoo" => didgeridoo(&mut rng),
        "bit" => bit_lead(),
        "banjo" => banjo(),
        "pling" => pling(),
        "copper_horn_0" => copper_horn(0),
        "copper_horn_1" => copper_horn(1),
        "copper_horn_2" => copper_horn(2),
        "copper_horn_3" => copper_horn(3),
        _ => harp(),
    }
}

/// 竖琴：温暖拨弦与自然偶次泛音衰减。
fn harp() -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.55)];
    add_modal(
        &mut out,
        0,
        0.75,
        &[FSHARP4, FSHARP4 * 2.0, FSHARP4 * 3.0, FSHARP4 * 4.0],
        &[1.0, 0.45, 0.22, 0.08],
        &[0.24, 0.14, 0.09, 0.05],
        0.0008,
        0.004,
    );
    finish(&mut out, 0.002, 0.08, 0.56);
    out
}

/// 贝斯：F#2 浑厚低频拨弦。
fn bass() -> Vec<f32> {
    let f = FSHARP4 * 0.25;
    let mut out = vec![0.0; len_of(0.48)];
    add_modal(
        &mut out,
        0,
        0.85,
        &[f, f * 2.0, f * 3.0, f * 4.0],
        &[1.0, 0.65, 0.28, 0.12],
        &[0.22, 0.14, 0.08, 0.04],
        0.001,
        0.025,
    );
    let mut lp = Biquad::lowpass(620.0, 0.75);
    for s in &mut out {
        *s = lp.step(*s);
    }
    finish(&mut out, 0.002, 0.06, 0.62);
    out
}

/// 底鼓：紧致低音滑频冲击与极短鼓皮瞬态。
fn basedrum(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.28)];
    add_tone(&mut out, 0, 0.95, 165.0, 48.0, 0.085, 0.18);
    add_grains(&mut out, 6, 4.0, 10.0, 120.0, 420.0, 0.28, rng);
    finish(&mut out, 0.001, 0.05, 0.64);
    out
}

/// 小军鼓：腔体击打加高频响弦颗粒噪云。
fn snare(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.24)];
    add_tone(&mut out, 0, 0.62, 235.0, 140.0, 0.045, 0.15);
    let mut bp = Biquad::bandpass(2400.0, 0.65);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        *s += bp.step(rng.noise()) * (-t / 0.055).exp() * 0.72;
    }
    finish(&mut out, 0.001, 0.04, 0.56);
    out
}

/// 踩镲：脆短金属高频噪云与非谐泛音。
fn hat(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; len_of(0.11)];
    let mut hp_a = Biquad::bandpass(6200.0, 0.75);
    let mut hp_b = Biquad::bandpass(8400.0, 1.1);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let n = rng.noise();
        *s = (hp_a.step(n) * 0.6 + hp_b.step(n) * 0.4) * (-t / 0.024).exp();
    }
    finish(&mut out, 0.001, 0.02, 0.44);
    out
}

/// 钟：明亮 F#5 金属钟体与微拍频泛音。
fn bell_tone() -> Vec<f32> {
    let f = FSHARP4 * 2.0;
    let mut out = vec![0.0; len_of(0.95)];
    add_modal(
        &mut out,
        0,
        0.65,
        &[f, f * 2.0, f * 2.756, f * 4.07],
        &[1.0, 0.48, 0.32, 0.16],
        &[0.45, 0.30, 0.18, 0.09],
        0.0022,
        0.0,
    );
    finish(&mut out, 0.002, 0.14, 0.52);
    out
}

/// 长笛：柔和起音、呼吸噪声与基频主导的温暖管音。
fn flute(rng: &mut Rng) -> Vec<f32> {
    let f = FSHARP4 * 2.0;
    let n = len_of(0.55);
    let mut out = vec![0.0; n];
    let mut bp = Biquad::bandpass(f * 1.4, 2.2);
    let mut phase = 0.0f32;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let u = i as f32 / n as f32;
        let vib = 1.0 + 0.006 * (TAU * 5.2 * t).sin() * (t * 4.0).min(1.0);
        phase += TAU * f * vib / RATE as f32;
        let atk = (t / 0.032).min(1.0);
        let env = atk * (1.0 - u).powf(0.85);
        let breath = bp.step(rng.noise()) * (0.16 * (-t / 0.07).exp() + 0.05);
        *s = (phase.sin() + 0.18 * (2.0 * phase).sin() + breath) * env;
    }
    finish(&mut out, 0.006, 0.09, 0.52);
    out
}

/// 风铃：清透冰晶泛音与闪烁失谐。
fn chime() -> Vec<f32> {
    let f = FSHARP4 * 2.0;
    let mut out = vec![0.0; len_of(0.75)];
    add_modal(
        &mut out,
        0,
        0.58,
        &[f, f * 2.01, f * 3.98, f * 5.03],
        &[0.9, 0.55, 0.25, 0.14],
        &[0.34, 0.24, 0.13, 0.07],
        0.0038,
        0.0,
    );
    finish(&mut out, 0.002, 0.14, 0.50);
    out
}

/// 吉他：F#3 弹拨音头加中频谐波体声。
fn guitar() -> Vec<f32> {
    let f = FSHARP4 * 0.5;
    let mut out = vec![0.0; len_of(0.56)];
    add_modal(
        &mut out,
        0,
        0.72,
        &[f, f * 2.0, f * 3.0, f * 4.0, f * 5.0],
        &[1.0, 0.72, 0.42, 0.22, 0.10],
        &[0.24, 0.18, 0.12, 0.08, 0.05],
        0.0012,
        0.008,
    );
    finish(&mut out, 0.002, 0.08, 0.55);
    out
}

/// 木琴：短促干脆的木质共振敲击。
fn xylophone() -> Vec<f32> {
    let f = FSHARP4 * 2.0;
    let mut out = vec![0.0; len_of(0.28)];
    add_modal(
        &mut out,
        0,
        0.78,
        &[f, f * 3.0, f * 5.1],
        &[1.0, 0.36, 0.12],
        &[0.085, 0.042, 0.022],
        0.0006,
        0.0,
    );
    finish(&mut out, 0.001, 0.04, 0.58);
    out
}

/// 钢片琴：柔和金属长尾音片敲击。
fn iron_xylophone() -> Vec<f32> {
    let f = FSHARP4 * 2.0;
    let mut out = vec![0.0; len_of(0.52)];
    add_modal(
        &mut out,
        0,
        0.65,
        &[f, f * 2.0, f * 3.01, f * 4.04],
        &[1.0, 0.32, 0.24, 0.09],
        &[0.22, 0.15, 0.08, 0.04],
        0.0018,
        0.0,
    );
    finish(&mut out, 0.002, 0.08, 0.54);
    out
}
