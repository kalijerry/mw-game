//! 日月露出几成：2×1 的贴图，依次太阳、月亮。两张轮换着记上一帧。
use super::frame::FrameBuffer;
use super::kit;
use crate::caps::{Channel, Channels};
use crate::lens::{LensGpu, LensInputs, LensPass};
use wgpu::*;

pub(super) struct Visibility {
    frame: FrameBuffer,
    pipeline: RenderPipeline,
    history: Option<[TextureView; 2]>,
    at: usize,
}

impl Visibility {
    pub(super) fn new(device: &Device) -> Self {
        let module = kit::module(device, kit::VISIBILITY);
        Self {
            frame: FrameBuffer::new(device),
            pipeline: kit::pipeline(
                device,
                &module,
                ("screen", "visible"),
                kit::MONO,
                kit::Mix::Replace,
            ),
            history: None,
            at: 0,
        }
    }
}

impl LensPass for Visibility {
    fn needs(&self) -> Channels {
        Channels::of(&[Channel::Depth])
    }

    fn record(&mut self, gpu: &mut LensGpu<'_>, inputs: &LensInputs<'_>) -> Option<TextureView> {
        let o = inputs.settings.optics;
        if o.flare <= 0. && o.ghosts <= 0. {
            self.history = None;
            return None;
        }
        let depth = inputs.depth?;
        // 宽高比按画面算；没有颜色时按深度图。
        let shown = inputs.color.unwrap_or(depth).texture().size();
        let first = self.history.is_none();
        let device = gpu.device;
        let history = self.history.get_or_insert_with(|| {
            [0, 1].map(|_| kit::view(&kit::texture(device, [2, 1], 1, kit::MONO)))
        });
        self.frame
            .write(gpu.queue, inputs, [shown.width, shown.height], first);
        let (was, now) = (&history[self.at], &history[1 - self.at]);
        let group = kit::bind(
            device,
            &self.pipeline,
            &[
                (0, self.frame.buffer.as_entire_binding()),
                (2, BindingResource::TextureView(was)),
                (5, BindingResource::TextureView(depth)),
            ],
        );
        kit::draw(gpu.encoder, now, kit::CLEAR, &self.pipeline, &group);
        self.at = 1 - self.at;
        Some(now.clone())
    }
}
