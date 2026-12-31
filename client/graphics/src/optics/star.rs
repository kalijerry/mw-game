//! 星芒：三个方向各做两级拉长模糊，第三级直接叠到结果上。
use super::kit;
use wgpu::*;

/// 半条芒长，占画面高。
const LENGTH: f32 = 0.2;
/// 芒的朝向，度：避开横平竖直。
const ANGLES: [f32; 3] = [12., 72., 132.];

struct Arm {
    /// 三级各自的常数。
    steps: [Buffer; 3],
}

pub(super) struct Star {
    grade: RenderPipeline,
    rays: RenderPipeline,
    key: [u32; 2],
    swap: [TextureView; 2],
    arms: [Arm; 3],
}

impl Star {
    pub(super) fn fits(&self, source: &Texture) -> bool {
        self.key == [source.width(), source.height()]
    }

    pub(super) fn new(device: &Device, source: &Texture) -> Self {
        let size = [source.width(), source.height()];
        let module = kit::module(device, kit::STAR);
        let make = |fs, mix| kit::pipeline(device, &module, ("screen", fs), kit::HDR, mix);
        // 一步在画面上多长（按高为 1）；三级合起来正好是半条芒长。
        let first = LENGTH / 63.;
        let lod = (first * size[1] as f32).max(1.).log2();
        let arms = ANGLES.map(|degrees| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let aspect = size[0] as f32 / size[1] as f32;
            let steps = [(1., lod), (4., 0.), (16., 0.)].map(|(scale, lod)| {
                let step = first * scale;
                kit::params(
                    device,
                    [cos * step / aspect, sin * step, step / LENGTH, lod],
                )
            });
            Arm { steps }
        });
        Self {
            grade: make("grade", kit::Mix::Replace),
            rays: make("rays", kit::Mix::Add),
            key: size,
            swap: [0, 1].map(|_| kit::view(&kit::texture(device, size, 1, kit::HDR))),
            arms,
        }
    }

    /// 把三个方向都画进 `out`。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        sampler: &Sampler,
        frame: &Buffer,
        source: &TextureView,
        out: &TextureView,
    ) {
        for arm in &self.arms {
            let mut from = source;
            for (step, to) in arm.steps[..2].iter().zip(&self.swap) {
                let group = kit::bind(
                    device,
                    &self.grade,
                    &[
                        (1, BindingResource::Sampler(sampler)),
                        (2, BindingResource::TextureView(from)),
                        (6, step.as_entire_binding()),
                    ],
                );
                kit::draw(encoder, to, kit::CLEAR, &self.grade, &group);
                from = to;
            }
            let group = kit::bind(
                device,
                &self.rays,
                &[
                    (0, frame.as_entire_binding()),
                    (1, BindingResource::Sampler(sampler)),
                    (2, BindingResource::TextureView(from)),
                    (6, arm.steps[2].as_entire_binding()),
                ],
            );
            kit::draw(encoder, out, LoadOp::Load, &self.rays, &group);
        }
    }
}
