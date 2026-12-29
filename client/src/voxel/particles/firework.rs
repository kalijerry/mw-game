//! 烟花火箭尾迹与 16 色多形态（球形/星形/爆裂/闪烁星簇）粒子发射器。

use super::{
    EmitterShape, EmitterSpec, Particle, ParticleLevel, ParticleRng, ParticleSource,
    ParticleSprite, ParticleSystem,
};
use std::f32::consts::TAU;

/// 烟花爆裂形态（与 `mw_sandbox::glide::FireworkShape` 一一对应）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireworkBurstShape {
    /// 球形均匀扩散。
    Ball,
    /// 五角星放射扩散。
    Star,
    /// 密集爆裂火花。
    Burst,
    /// 闪烁星簇。
    Cluster,
}

/// 烟花火箭飞行尾迹粒子预设。
pub fn firework_trail(origin: [f64; 3], color: [f32; 3]) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.12),
        count: 6,
        vel_min: [-0.8, -0.6, -0.8],
        vel_max: [0.8, 0.8, 0.8],
        life_min: 0.25,
        life_max: 0.65,
        size_min: 0.055,
        size_max: 0.11,
        end_size_scale: 0.2,
        color: [color[0], color[1], color[2], 0.96],
        source: ParticleSource::Sprite(ParticleSprite::Spark),
        gravity: 0.12,
        drag: 1.8,
        collide: false,
        uv_chip: false,
    }
}

/// 生成一次指定颜色与形态的烟花爆裂粒子批次。
pub fn firework_burst(
    origin: [f64; 3],
    color: [f32; 3],
    shape: FireworkBurstShape,
    twinkle: bool,
    level: ParticleLevel,
    rng: &mut ParticleRng,
) -> Vec<Particle> {
    if level == ParticleLevel::Off {
        return Vec::new();
    }
    let base_count: u32 = match shape {
        FireworkBurstShape::Ball => 32,
        FireworkBurstShape::Star => 35,
        FireworkBurstShape::Burst => 48,
        FireworkBurstShape::Cluster => 40,
    };
    let count = if level == ParticleLevel::All {
        base_count
    } else {
        ((base_count as f32 * level.density()).ceil() as u32).max(8)
    };
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let dir = match shape {
            FireworkBurstShape::Ball => {
                let z = rng.range(-1.0, 1.0);
                let theta = rng.range(0.0, TAU);
                let r = (1.0 - z * z).max(0.0).sqrt();
                [r * theta.cos(), z, r * theta.sin()]
            }
            FireworkBurstShape::Star => {
                let angle = (i as f32 / count as f32) * TAU;
                let lobe = if (angle * 5.0).cos() >= 0.0 {
                    1.0
                } else {
                    0.45
                };
                let z = rng.range(-0.18, 0.18);
                [angle.cos() * lobe, angle.sin() * lobe, z]
            }
            FireworkBurstShape::Burst => {
                let z = rng.range(-0.3, 1.0);
                let theta = rng.range(0.0, TAU);
                let r = (1.0 - z * z).max(0.0).sqrt();
                [r * theta.cos(), z, r * theta.sin()]
            }
            FireworkBurstShape::Cluster => {
                let cluster = ((i % 4) as f32) * (TAU * 0.25);
                let jitter_x = rng.range(-0.35, 0.35);
                let jitter_y = rng.range(-0.35, 0.35);
                let jitter_z = rng.range(-0.35, 0.35);
                [
                    cluster.cos() * 0.7 + jitter_x,
                    0.25 + jitter_y,
                    cluster.sin() * 0.7 + jitter_z,
                ]
            }
        };
        let speed = match shape {
            FireworkBurstShape::Burst => rng.range(4.5, 9.5),
            FireworkBurstShape::Star => rng.range(4.0, 7.0),
            FireworkBurstShape::Cluster => rng.range(3.2, 6.2),
            FireworkBurstShape::Ball => rng.range(3.8, 6.4),
        };
        let tint = if twinkle && i % 2 == 0 {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [color[0], color[1], color[2], 1.0]
        };
        let max_life = if twinkle {
            rng.range(0.55, 1.35)
        } else {
            rng.range(0.45, 0.95)
        };
        let size = if twinkle && i % 3 == 0 { 0.14 } else { 0.095 };
        out.push(Particle {
            pos: origin,
            prev_pos: origin,
            vel: [dir[0] * speed, dir[1] * speed, dir[2] * speed],
            age: 0.0,
            max_life,
            size,
            end_size: size * 0.22,
            color: tint,
            source: ParticleSource::Sprite(ParticleSprite::Spark),
            gravity: 0.35,
            drag: 1.35,
            collide: false,
            block_light: 15,
            sky_light: 15,
            spin: rng.range(0.0, TAU),
            uv: [0.0, 0.0, 1.0, 1.0],
            flat: false,
        });
    }
    out
}

impl ParticleSystem {
    /// 发射烟花火箭飞行尾迹粒子。
    pub fn emit_firework_trail(&mut self, at: [f64; 3], color: [f32; 3]) {
        self.emit(&firework_trail(at, color));
    }

    /// 发射 16 色多形态烟花爆裂粒子。
    pub fn emit_firework_burst(
        &mut self,
        at: [f64; 3],
        color: [f32; 3],
        shape: FireworkBurstShape,
        twinkle: bool,
    ) {
        if self.level == ParticleLevel::Off {
            return;
        }
        for p in firework_burst(at, color, shape, twinkle, self.level, &mut self.rng) {
            self.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firework_burst_emits_all_shapes_and_respects_off_level() {
        let mut rng = ParticleRng::new(123);
        for shape in [
            FireworkBurstShape::Ball,
            FireworkBurstShape::Star,
            FireworkBurstShape::Burst,
            FireworkBurstShape::Cluster,
        ] {
            let ps = firework_burst(
                [0.0, 20.0, 0.0],
                [0.9, 0.3, 0.2],
                shape,
                true,
                ParticleLevel::All,
                &mut rng,
            );
            assert!(ps.len() >= 30);
            assert!(ps.iter().all(|p| p.block_light == 15));
        }
        let off = firework_burst(
            [0.0; 3],
            [1.0; 3],
            FireworkBurstShape::Ball,
            false,
            ParticleLevel::Off,
            &mut rng,
        );
        assert!(off.is_empty());
    }
}
