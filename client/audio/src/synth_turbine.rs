//! 汽轮机嗡鸣的离线资源缺失回退音：默认资源包已由 `tools/build_sounds.py` 合成
//! `turbine_1.wav`，本模块仅在资源包缺文件或不可读时提供首尾可叠接的确定性回退音。

use crate::synth_dsp::{Rng, RATE};

/// 汽轮机嗡鸣一段的长度，和两段起点相隔的长度（秒）：差出来的一截前一段淡出、后一段淡入。
const TURBINE_S: f32 = 2.5;
/// 每隔这么久接上下一段，音量不起伏（秒，按原音高）。
pub const TURBINE_STEP_S: f32 = 2.0;

/// 汽轮机：低频嗡鸣加一层气流声。各音在 [`TURBINE_STEP_S`] 里都是整数个周期，叠着接上时对得齐。
pub(crate) fn turbine(seed: u32) -> Vec<f32> {
    const TONES: [(f32, f32); 5] = [
        (50.0, 0.30),
        (100.0, 0.34),
        (150.0, 0.14),
        (300.0, 0.07),
        (437.0, 0.04),
    ];
    let rate = RATE as f32;
    let (n, edge) = ((TURBINE_S * rate) as usize, TURBINE_S - TURBINE_STEP_S);
    let mut noise = Rng::new(seed);
    let mut low = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / rate;
            low += (noise.noise() - low) * 0.12;
            let hum: f32 = TONES
                .iter()
                .map(|(f, loud)| (std::f32::consts::TAU * f * t).sin() * loud)
                .sum();
            let env = (t / edge).min(1.0) * ((TURBINE_S - t) / edge).min(1.0);
            (hum + low * 0.35) * env * 0.6
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth;

    #[test]
    fn fallback_is_deterministic_and_repitches_with_speed() {
        let base = synth::placeholder("turbine");
        assert_eq!(base, synth::placeholder("turbine"));
        assert_eq!(base.samples.len(), (TURBINE_S * RATE as f32) as usize);
        let slow = synth::repitch(&base, 0.55);
        let fast = synth::repitch(&base, 1.0);
        assert!(slow.samples.len() > fast.samples.len());
    }
}
