//! 连通压载格共用充水率。只在改船时合计质量分布，物理步内按总水重缩放。
use crate::{Cell3, Mass};

/// 均匀分摊一个质量单位时的质心和中心惯量。
#[derive(Default)]
pub(super) struct Distribution {
    center: [f32; 3],
    inertia: [f32; 6],
}

fn tensor([x, y, z]: [f64; 3]) -> [f64; 6] {
    [
        y * y + z * z,
        x * x + z * z,
        x * x + y * y,
        -x * y,
        -x * z,
        -y * z,
    ]
}

impl Distribution {
    pub fn of(tanks: &[Cell3]) -> Self {
        if tanks.is_empty() {
            return Self::default();
        }
        let inv = 1.0 / tanks.len() as f64;
        let mut center = [0.0; 3];
        for cell in tanks {
            for i in 0..3 {
                center[i] += f64::from(cell[i]) + 0.5;
            }
        }
        let center = center.map(|c| c * inv);
        let mut inertia = [0.0; 6];
        for cell in tanks {
            let d = std::array::from_fn(|i| f64::from(cell[i]) + 0.5 - center[i]);
            for (slot, v) in inertia.iter_mut().zip(tensor(d)) {
                *slot += v;
            }
        }
        // 每格压载按有隔板、无大范围晃动的均匀立方体处理。
        let inertia = std::array::from_fn(|i| {
            (inertia[i] * inv + if i < 3 { 1.0 / 6.0 } else { 0.0 }) as f32
        });
        Self {
            center: center.map(|x| x as f32),
            inertia,
        }
    }

    /// 平行轴定理：相对于新质心的附加项为两团质量的约化质量乘中心间距张量。
    pub fn combine(&self, mut base: Mass, water: f32) -> Mass {
        if water <= 0.0 {
            return base;
        }
        let ratio = water / (base.mass + water);
        let reduced = base.mass * ratio;
        let offset = std::array::from_fn(|i| f64::from(self.center[i] - base.center[i]));
        base.mass += water;
        for (v, d) in base.center.iter_mut().zip(offset) {
            *v += ratio * d as f32;
        }
        for ((v, i), shift) in base
            .inertia
            .iter_mut()
            .zip(self.inertia)
            .zip(tensor(offset))
        {
            *v += i * water + reduced * shift as f32;
        }
        base
    }
}
