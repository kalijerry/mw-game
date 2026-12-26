//! 只给朝向画面的几盏聚光灯算空气散射。与表面照明共用选灯顺序和灯号。
use super::{Entry, Table};
use crate::voxel::pack::Tier;
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy)]
pub(in crate::voxel) struct BeamBounds {
    low: Vec2,
    high: Vec2,
}

impl BeamBounds {
    pub(in crate::voxel) fn pixels(self, width: u32, height: u32) -> [u32; 4] {
        let size = Vec2::new(width as f32, height as f32);
        let a = (self.low * size).floor().as_uvec2();
        let b = (self.high * size).ceil().as_uvec2();
        [a.x, a.y, b.x - a.x, b.y - a.y]
    }

    fn union(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }
}

impl Entry {
    /// 以外接方锥保守估计屏幕范围。横穿相机平面的锥体不裁剪，
    /// 锥尖在镜头正中时只需投影底面。
    fn screen(&self, eye: Vec3, proj: Mat4) -> Option<BeamBounds> {
        let apex = Vec3::from_slice(&self.at) - eye;
        let axis = Vec3::from_slice(&self.axis);
        let cos = self.axis[3];
        let range = self.at[3];
        let radius = range * (1. - cos * cos).max(0.).sqrt() / cos.max(1e-5);
        let centre = apex + axis * range;
        let (u, v) = axis.any_orthonormal_pair();
        let a = (u + v) * radius;
        let b = (u - v) * radius;
        let mut low = Vec2::ONE;
        let mut high = Vec2::ZERO;
        let mut behind = false;
        let mut ahead = false;
        let corners = [centre + a, centre - a, centre + b, centre - b];
        let tip = (apex.length_squared() > 1e-8).then_some(apex);
        for p in corners.into_iter().chain(tip) {
            let q = proj * p.extend(1.);
            if q.w <= 0. {
                behind = true;
                continue;
            }
            ahead = true;
            let uv = q.truncate().truncate() * Vec2::new(0.5, -0.5) / q.w + Vec2::splat(0.5);
            low = low.min(uv);
            high = high.max(uv);
        }
        if behind && ahead {
            return Some(BeamBounds {
                low: Vec2::ZERO,
                high: Vec2::ONE,
            });
        }
        low = low.max(Vec2::ZERO);
        high = high.min(Vec2::ONE);
        low.cmplt(high).all().then_some(BeamBounds { low, high })
    }
}

impl Table {
    pub(in crate::voxel) fn prepare_beams(
        &mut self,
        tier: Tier,
        eye: Vec3,
        proj: Mat4,
        smoke: impl Iterator<Item = ([f32; 4], f32)>,
    ) -> Option<BeamBounds> {
        let visible = self
            .sources
            .iter()
            .take_while(|l| l.at[3] > 0.)
            .enumerate()
            .filter(|(_, l)| l.axis[3] >= 0.)
            .filter_map(|(i, l)| l.screen(eye, proj).map(|bounds| (i, bounds)));
        let bounds = self
            .beams
            .iter_mut()
            .take(tier.beam_limit())
            .zip(visible)
            .map(|(id, (i, bounds))| {
                *id = (i + 1) as u32;
                bounds
            })
            .reduce(BeamBounds::union)?;
        // 烟是软面片。只传与光锥相交的几团，不在每个像素遍历整套粒子。
        let mut puffs = self.smoke.iter_mut();
        for (pos, alpha) in smoke {
            let at = Vec3::from_slice(&pos);
            let radius = pos[3] * alpha.clamp(0., 1.).sqrt();
            if radius <= 0.01
                || !self.beams.iter().take_while(|&&id| id != 0).any(|&id| {
                    let lamp = self.sources[id as usize - 1];
                    let delta = at - Vec3::from_slice(&lamp.at);
                    let axial = delta.dot(Vec3::from_slice(&lamp.axis));
                    let d = delta.length();
                    d < lamp.at[3] + radius && axial + radius >= d * lamp.axis[3]
                })
            {
                continue;
            }
            let Some(slot) = puffs.next() else { break };
            *slot = (at - eye).extend(radius).to_array();
        }
        Some(bounds)
    }
}
