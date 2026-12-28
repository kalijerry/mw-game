//! 机器动静的缺资源回退音；默认资源包里的文件由 `tools/build_sounds.py` 合成。

use crate::synth_dsp::{Rng, RATE};
use std::f32::consts::TAU;

/// 一段比接续间隔多出的长度，前后两段在这里交叠（秒）。
const EDGE_S: f32 = 0.2;
/// 每隔这么久接上下一段（秒）。
pub const MACHINE_STEP_S: f32 = 1.0;

pub(crate) fn machine(kind: &str, seed: u32) -> Vec<f32> {
    let rate = RATE as f32;
    let n = ((MACHINE_STEP_S + EDGE_S) * rate) as usize;
    let mut noise = Rng::new(seed);
    let mut low = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / rate;
            // 在一个接续间隔里打转，叠着接上时对得齐。
            let at = t % MACHINE_STEP_S;
            low += (noise.noise() - low) * 0.12;
            let tone = |f: f32| (TAU * f * at).sin();
            let body = match kind {
                "press" => {
                    let hit = (at - 0.4).max(0.);
                    let ring = if at >= 0.4 { (-hit * 14.).exp() } else { 0. };
                    ring * (tone(70.) * 0.8 + tone(410.) * 0.15 + low) + tone(60.) * 0.05
                }
                "turn" => {
                    (tone(110.) * 0.2 + tone(220.) * 0.08 + low * 0.5) * (0.8 + 0.2 * tone(8.))
                }
                "shake" => low * (0.5 + 0.5 * tone(6.)).powi(3) * 1.4,
                _ => tone(80.) * 0.22 + tone(160.) * 0.1 + low * 0.2,
            };
            let env = (t / EDGE_S).min(1.0) * ((MACHINE_STEP_S + EDGE_S - t) / EDGE_S).min(1.0);
            (body * env * 0.5).clamp(-1.0, 1.0)
        })
        .collect()
}
