//! 按当前粒子的剩余能量保留至多八个火花光源，不另建独立的生命周期。
use crate::voxel::{
    effects::Effects,
    lighting::{Beam, LocalLight},
    VoxelRenderer,
};
use glam::{DVec3, Vec3};
use mw_scene::voxel::particles::{Particle, ParticleSource, ParticleSprite};

fn collect(particles: &[Particle], count: u8, picked: &mut Vec<LocalLight>) {
    let limit = usize::from(count.min(8));
    if limit == 0 {
        return;
    }
    for p in particles {
        if !matches!(p.source, ParticleSource::Sprite(ParticleSprite::Spark)) {
            continue;
        }
        let at = DVec3::from(p.pos);
        let [r, g, b, alpha] = p.current_color();
        let rgb = Vec3::new(r, g, b);
        let area = (p.current_size() * 9.).clamp(0., 1.);
        let power = alpha * alpha * area * area * 2.5;
        if !at.is_finite() || !power.is_finite() || !rgb.is_finite() || power < 0.001 {
            continue;
        }
        let light = LocalLight {
            id: 0,
            at,
            color: rgb.clamp(Vec3::ZERO, Vec3::ONE),
            intensity: power,
            range: 10.,
            beam: Beam::Point,
        };
        // 亮度相同按位置和颜色排，粒子顺序不影响结果；同一团的光不过曝。
        let lower = |other: &LocalLight| {
            other
                .intensity
                .total_cmp(&power)
                .then_with(|| other.at.to_array().partial_cmp(&at.to_array()).unwrap())
                .then_with(|| {
                    other
                        .color
                        .to_array()
                        .partial_cmp(&light.color.to_array())
                        .unwrap()
                })
                .is_gt()
        };
        let n = picked.partition_point(lower);
        if n >= limit || picked[..n].iter().any(|l| l.at.distance_squared(at) < 1.) {
            continue;
        }
        if let Some(i) = picked[n..]
            .iter()
            .position(|l| l.at.distance_squared(at) < 1.)
        {
            picked.remove(n + i);
        } else if picked.len() == limit {
            picked.pop();
        }
        picked.insert(n, light);
    }
    for (i, light) in picked.iter_mut().enumerate() {
        light.id = (1 << 61) | i as u64;
    }
}

impl VoxelRenderer {
    pub(in crate::voxel) fn collect_sparks(&mut self, particles: &[Particle]) {
        if let Some(style) = self.active_lamp_style() {
            collect(particles, style.sparks, &mut self.spark_lights);
        }
    }

    /// 云层只取两盏最亮的高空火花，远离云底的地面火花不增加步进开销。
    pub(in crate::voxel) fn cloud_sparks(&self) -> [[f32; 4]; 4] {
        let mut out = [[0.; 4]; 4];
        if !self.effects.has(Effects::LAMP) || self.active_lamp_style().is_none() {
            return out;
        }
        let high = self.spark_lights.iter().filter(|s| s.at.y > 140.);
        for (i, s) in high.take(2).enumerate() {
            out[i * 2] = self.origin.local(s.at).extend(1.).to_array();
            out[i * 2 + 1] = (s.color * s.intensity).extend(0.).to_array();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_decay_and_order() {
        let mut sparks = [Particle {
            pos: [0.; 3],
            prev_pos: [0.; 3],
            vel: [0.; 3],
            age: 0.0,
            max_life: 0.0,
            size: 0.0,
            end_size: 0.0,
            color: [1.0; 4],
            source: ParticleSource::Sprite(ParticleSprite::Dust),
            gravity: 0.0,
            drag: 0.0,
            collide: false,
            block_light: 0,
            sky_light: 15,
            spin: 0.0,
            uv: [0.0, 0.0, 1.0, 1.0],
            flat: false,
        }; 16];
        for (i, spark) in sparks.iter_mut().enumerate() {
            spark.pos = [i as f64 * 2., 1., 3.];
            spark.size = 0.15;
            spark.max_life = 1.;
            spark.source = ParticleSource::Sprite(ParticleSprite::Spark);
            spark.color = [1.; 4];
        }
        let mut first = Vec::new();
        collect(&sparks, 10, &mut first);
        assert_eq!(first.len(), 8);
        sparks.reverse();
        let mut next = Vec::new();
        collect(&sparks, 8, &mut next);
        assert!(first.iter().zip(&next).all(|(a, b)| a.at == b.at));
        next.clear();
        sparks[0].age = 0.5;
        sparks[1].age = 1.;
        collect(&sparks[..2], 8, &mut next);
        assert_eq!(next.len(), 1);
        assert!(next[0].intensity < first[0].intensity);
    }
}
