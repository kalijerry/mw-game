//! 线性深水波叠加。相位只依赖位置和整数游戏时刻，跨区域不用搬运累积相位。

use super::{MediumField, MediumSample};
use std::f64::consts::TAU;

/// 车队的区域原点始终落在整周期上，世界和区域局部坐标得到同一波面。
const TILE: f64 = 1024.0;
/// 每项为两个方向的整数周期数、相对振幅、初相（圈）。总振幅不超过一格。
const MODES: [(f64, f64, f64, f64); 3] = [
    (19.0, 8.0, 0.55, 0.13),
    (-12.0, 35.0, 0.30, 0.57),
    (61.0, -27.0, 0.15, 0.82),
];

/// 介质中的涌浪配置。默认静水，按水域调小振幅可表示湖浪。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Waves {
    amplitude: f64,
    gravity: f64,
}

impl Waves {
    /// 总振幅（格）限于 0 到 1，重力大小（格/秒²）与该维度相同。无效值回退静水。
    #[must_use]
    pub fn new(amplitude: f64, gravity: f64) -> Self {
        if amplitude.is_finite() && amplitude > 0.0 && gravity.is_finite() && gravity > 0.0 {
            Self {
                amplitude: amplitude.min(1.0),
                gravity,
            }
        } else {
            Self::default()
        }
    }

    /// 给现有介质场叠加涌浪，不改变气压、温度或水密度。
    pub fn over<M: MediumField>(self, field: M) -> impl MediumField {
        Wavy { field, waves: self }
    }

    /// 固定本步相位，供同一时刻批量采样。静水无需逐格计算波浪。
    #[must_use]
    pub fn at(self, time_ms: u64) -> Option<WaveFrame> {
        if self.amplitude == 0.0 {
            return None;
        }
        let modes = MODES.map(|(x, z, weight, phase)| {
            let len = (x * x + z * z).sqrt();
            let k = TAU * len / TILE;
            // ω² = gk。量化为整毫秒周期，先取余再转浮点，长时间运行也不丢单步差。
            let period = ((1000.0 * TAU / (self.gravity * k).sqrt()).round() as u64).max(1);
            Mode {
                k,
                amplitude: self.amplitude * weight,
                omega: 1000.0 * TAU / period as f64,
                phase: TAU * (phase - (time_ms % period) as f64 / period as f64),
                kx: TAU * x / TILE,
                kz: TAU * z / TILE,
            }
        });
        Some(WaveFrame {
            modes,
            amplitude: self.amplitude,
        })
    }
}

struct Wavy<M> {
    field: M,
    waves: Waves,
}

impl<M: MediumField> MediumField for Wavy<M> {
    fn sample(&self, dim: &str, pos: [f64; 3], time_ms: u64) -> MediumSample {
        let mut sample = self.field.sample(dim, pos, time_ms);
        if sample.water_density > 0.0 {
            sample.waves = self.waves;
        }
        sample
    }
}

/// 局地水面与采样点水质点的瞬时速度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveSample {
    /// 世界系水面高度（格）。
    pub height: f64,
    /// 由解析坡度求得的朝上单位法线。
    pub normal: [f64; 3],
    /// 世界系轨道速度（格/秒）。向水下指数衰减，静水面以上取表面速度。
    pub velocity: [f64; 3],
}

impl WaveSample {
    fn flat(level: f64) -> Self {
        Self {
            height: if level.is_finite() { level } else { 0.0 },
            normal: [0.0, 1.0, 0.0],
            velocity: [0.0; 3],
        }
    }
}

impl MediumSample {
    /// 用地形提供的静水高度（格），在本样本的位置和时刻查询水面与轨道速度。
    #[must_use]
    pub fn water_surface(&self, level: f64) -> WaveSample {
        self.waves.at(self.time_ms).map_or_else(
            || WaveSample::flat(level),
            |w| w.sample(self.position, level),
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct Mode {
    k: f64,
    kx: f64,
    kz: f64,
    amplitude: f64,
    phase: f64,
    omega: f64,
}

/// 同一时刻共用的波数、频率与相位。不分配堆内存。
#[derive(Clone, Copy, Debug)]
pub struct WaveFrame {
    modes: [Mode; 3],
    amplitude: f64,
}

impl WaveFrame {
    /// 波峰、波谷相对静水面的绝对偏移上界（格），供整组干湿剔除。
    #[must_use]
    pub fn amplitude(&self) -> f64 {
        self.amplitude
    }

    /// 在指定位置查询水面与轨道速度。只要坡度和高度时传入静水高度作为纵坐标。
    #[must_use]
    #[inline]
    pub fn sample(&self, [x, y, z]: [f64; 3], level: f64) -> WaveSample {
        let mut out = WaveSample::flat(level);
        if !x.is_finite() || !y.is_finite() || !z.is_finite() || !level.is_finite() {
            return out;
        }
        // 周期是二的整数次幂，缩放和还原无舍入损失，避免逐点浮点取余。
        let wrap = |v: f64| v - (v / TILE).floor() * TILE;
        let (x, z) = (wrap(x), wrap(z));
        let depth = (level - y).max(0.0);
        for m in &self.modes {
            let (s, c) = (m.kx * x + m.kz * z + m.phase).sin_cos();
            let rise = m.amplitude * c;
            let fall = m.amplitude * s;
            out.height += rise;
            out.normal[0] += m.kx * fall;
            out.normal[2] += m.kz * fall;
            let speed = if depth > 0.0 {
                m.omega * (-m.k * depth).exp()
            } else {
                m.omega
            };
            let horizontal = speed * rise / m.k;
            out.velocity[0] += m.kx * horizontal;
            out.velocity[1] += speed * fall;
            out.velocity[2] += m.kz * horizontal;
        }
        let [nx, _, nz] = out.normal;
        let inv = (1.0 + nx * nx + nz * nz).sqrt().recip();
        out.normal = out.normal.map(|component| component * inv);
        out
    }
}
