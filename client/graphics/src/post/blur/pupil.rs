//! 每次换镜头或采样数才生成光瞳。每点存偏移、圆盘半径和归一化透射率。
use super::{Blur, Detail};
use crate::lens::{Bokeh, LensSettings};
use crate::optics::lenses::ResolvedLens;
use std::f32::consts::PI;

const HEADER: u64 = 48;
const MAX: usize = Detail::BEST.samples as usize;
pub(super) const UNIFORM_SIZE: u64 = HEADER + 16 + MAX as u64 * 16;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Key(ResolvedLens, Bokeh, usize);

impl Blur {
    pub fn set_lens(&mut self, queue: &wgpu::Queue, settings: &LensSettings) {
        if !settings.optical.enabled {
            self.pupil = None;
            return;
        }
        let lens = settings.optical.resolved();
        let bokeh = settings.bokeh.clamped();
        let n = self.detail.samples.clamp(1, Detail::BEST.samples) as usize;
        let key = Key(lens, bokeh, n);
        if self.pupil == Some(key) {
            return;
        }
        let mut data = [[0.; 4]; MAX + 1];
        data[0] = [
            lens.swirl,
            lens.cat_eye,
            lens.squeeze_x.recip(),
            bokeh.axial,
        ];
        fill(&mut data[1..=n], lens, bokeh);
        queue.write_buffer(&self.values, HEADER, bytemuck::cast_slice(&data[..=n]));
        self.pupil = Some(key);
    }
}

fn fill(points: &mut [[f32; 4]], lens: ResolvedLens, bokeh: Bokeh) {
    let count = points.len() as f32;
    let sector = PI / f32::from(lens.blades);
    let mut sum = 0.;
    for (k, point) in points.iter_mut().enumerate() {
        let angle = k as f32 * 2.399_963_1;
        let r2 = (k as f32 + 0.5) / count;
        let r = r2.sqrt();
        let local = (angle + sector).rem_euclid(2. * sector) - sector;
        let polygon = sector.cos() / local.cos();
        let edge = polygon + (1. - polygon) * bokeh.roundness;
        // 球差让近轴光线集中在芯部，边缘光线扩散成柔晕。
        let radius = edge * r * (1. + lens.soft_focus * (1.4 * r2 - 0.75));
        let (sin, cos) = angle.sin_cos();
        let fade = (1. - r2).powf(2. * lens.apodization + (-bokeh.rim).max(0.));
        let ring = 1. + 6. * bokeh.rim.max(0.) * r2.powi(5);
        // 叶片裁切的面积变化按半径平方补偿。前景覆盖率也依赖权重和。
        let weight = edge * edge * fade * ring;
        *point = [cos * radius, sin * radius, r, weight];
        sum += weight;
    }
    for p in points {
        p[3] *= count / sum;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pupil_preserves_flat_fields() {
        for id in 0..=18 {
            let lens = crate::optics::OpticalLens {
                preset_id: id,
                ..Default::default()
            }
            .resolved();
            for rim in [-1., 0., 1.] {
                let mut points = [[0.; 4]; MAX];
                fill(
                    &mut points,
                    lens,
                    Bokeh {
                        rim,
                        ..Default::default()
                    },
                );
                assert!(points.iter().flatten().all(|v| v.is_finite()));
                assert!(points.iter().all(|p| p[3] >= 0.));
                let sum = points.iter().map(|p| p[3]).sum::<f32>();
                assert!((sum - MAX as f32).abs() < 0.001);
            }
        }
    }
}
