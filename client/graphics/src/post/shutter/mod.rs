//! 在测光、景深和界面之前对线性颜色积分。静态曝光和动态模糊互斥，共用一个输出。
mod pass;

use crate::caps::Request;
use crate::lens::{LensGpu, LensSettings, Shutter};
use crate::view::Lens;
use crate::{Quality, Renderer};
use pass::Pass;
use wgpu::TextureView;

pub(crate) const SOURCE: &str = include_str!("shutter.wgsl");

pub(crate) struct Input<'a> {
    pub lens: &'a Lens,
    pub settings: LensSettings,
    pub quality: Quality,
    pub request: Option<Request>,
    pub delta_ms: f32,
    pub color: &'a TextureView,
    pub motion: Option<&'a TextureView>,
    pub depth: Option<&'a TextureView>,
}

/// 秒表与场景时间分离。画面里的水和星空必须能动，只有相机要静止。
#[derive(Clone, Copy, PartialEq)]
struct Shot {
    camera: Lens,
    settings: LensSettings,
    quality: Quality,
    request: Option<Request>,
    upscaled: bool,
    size: [u32; 2],
}

#[derive(Default)]
pub(crate) struct Integration {
    pass: Option<Box<Pass>>,
    dimension: String,
    history: Option<(Shot, f64)>,
}

impl Renderer {
    /// 传送两端坐标可能完全相同，不能只比较相机矩阵。
    pub fn shutter_dimension(&mut self, dimension: &str) {
        if self.lens.settings.shutter == Shutter::Off {
            return;
        }
        if let Some(post) = self.stage.post.as_mut() {
            post.shutter.dimension(dimension);
        }
    }
}

impl Integration {
    fn dimension(&mut self, name: &str) {
        if self.dimension != name {
            name.clone_into(&mut self.dimension);
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.history = None;
    }

    // 最后一帧只占剩余时间。到时定格，直到相机或设置改变。
    fn weight(&mut self, shot: Shot, dt: f64, duration: f64) -> f32 {
        let (last, elapsed) = self.history.get_or_insert((shot, 0.));
        if *last != shot {
            *last = shot;
            *elapsed = 0.;
        }
        let part = dt.min(duration - *elapsed);
        *elapsed += part;
        (part / *elapsed) as f32
    }

    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        input: Input<'_>,
    ) -> Option<TextureView> {
        let mode = input.settings.shutter;
        let seconds = input.settings.basic.camera.shutter;
        let dt = input.delta_ms * 0.001;
        if mode == Shutter::Off
            || !seconds.is_finite()
            || seconds <= 0.001
            || !dt.is_finite()
            || dt <= 0.
            || (mode == Shutter::Motion && (input.motion.is_none() || input.depth.is_none()))
        {
            self.reset();
            self.pass = None;
            return None;
        }
        let texture = input.color.texture();
        let size = [texture.width(), texture.height()];
        let (param, guides) = if mode == Shutter::Long {
            let shot = Shot {
                camera: Lens {
                    seconds: 0.,
                    ..*input.lens
                },
                settings: input.settings,
                quality: input.quality,
                request: input.request,
                upscaled: input.motion.is_some(),
                size,
            };
            // 超过快门时间的一次卡顿只能结清最后一帧，不能丢掉已积累的光。
            if seconds <= dt && self.history.is_none_or(|(last, _)| last != shot) {
                self.reset();
                self.pass = None;
                return None;
            }
            let weight = self.weight(shot, dt.into(), seconds.min(30.).into());
            if weight <= 0. {
                return self.pass.as_ref().map(|p| p.output.clone());
            }
            (weight, None)
        } else {
            self.reset();
            let guides = input.motion.zip(input.depth)?;
            ((seconds / dt).min(2.), Some(guides))
        };
        if self.pass.as_ref().is_none_or(|p| p.mode != mode) {
            self.pass = Some(Box::new(Pass::new(device, mode, size)));
        }
        let pass = self.pass.as_mut()?;
        pass.record(
            &mut LensGpu {
                device,
                queue,
                encoder,
            },
            size,
            input.color,
            guides,
            param,
        );
        Some(pass.output.clone())
    }
}

#[cfg(test)]
mod tests;
