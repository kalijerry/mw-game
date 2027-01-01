//! 景深：离对焦点越远越虚。只读线性颜色和单采样深度，写一张同样大小的线性颜色。
//!
//! 对焦在画面中间，转头后慢慢对上。各通道的做法见 `blur.wgsl`。
use super::EXPOSURE;
use crate::pipeline::Output;
use crate::targets::{self, WIDE};
use crate::view::NEAR;
use wgpu::*;

mod detail;
pub use detail::Detail;
mod group;
mod pupil;
use group::layout;
use group::pass;
use group::sheet;

/// 画面高度的几分之几：距离倒数每差 1（比如 1 格远和无穷远），虚化半径差多少。
const APERTURE: f32 = 0.02;
/// 虚化半径上限，画面高度的几分之几。
const WIDEST: f32 = 0.016;
/// 对焦快慢：每秒向新焦点靠近的速率。
const FOCUS_PER_SECOND: f32 = 5.;

/// 随窗口尺寸重建的贴图。
struct Sheets {
    size: [u32; 2],
    half: TextureView,
    behind: TextureView,
    front: TextureView,
    result: TextureView,
}

pub struct Blur {
    detail: Detail,
    pupil: Option<pupil::Key>,
    layout: BindGroupLayout,
    sampler: Sampler,
    values: Buffer,
    measure: RenderPipeline,
    half: RenderPipeline,
    gather: RenderPipeline,
    lay: RenderPipeline,
    focus: TextureView,
    blank: TextureView,
    sheets: Option<Sheets>,
    focused: bool,
}

/// 一帧的输入。
pub struct Shot<'a> {
    /// 线性颜色，尺寸不限。
    pub color: &'a TextureView,
    /// 单采样深度，尺寸不限。
    pub depth: &'a TextureView,
    pub far: f32,
    /// 焦点后面和前面的东西各虚到平时的几倍，0 为始终清楚。
    pub open: [f32; 2],
    /// 对焦最近按多少格算。盯着脚边看时，这么远以内都清楚；0 为如实对焦。
    pub closest: f32,
    /// 手动对焦距离，格；`None` 对准画面中间。
    pub focus: Option<f32>,
    /// 虚化量，1 是原有强度。
    pub amount: f32,
    /// 结果的尺寸。
    pub size: [u32; 2],
    pub delta_ms: f32,
}

impl Blur {
    pub fn new(device: &Device, detail: Detail) -> Self {
        let module = device.create_shader_module(include_wgsl!("blur.wgsl"));
        let layout = layout(device);
        let pipelines = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("depth blur"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str, format, count, blend| {
            let target = Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            });
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipelines),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &vec![target; count],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            detail,
            pupil: None,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            values: device.create_buffer(&BufferDescriptor {
                label: Some("depth blur"),
                size: pupil::UNIFORM_SIZE,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            measure: make("measure", EXPOSURE, 1, Some(BlendState::ALPHA_BLENDING)),
            half: make("half", WIDE, 1, None),
            gather: make("gather", WIDE, 2, None),
            lay: make("lay", WIDE, 1, None),
            focus: sheet(device, "focus", [1, 1], EXPOSURE),
            blank: sheet(device, "blank", [1, 1], WIDE),
            sheets: None,
            focused: false,
            layout,
        }
    }

    /// 下一帧直接对到新焦点。
    pub fn reset(&mut self) {
        self.focused = false;
    }

    /// 换画得多细，只影响采样成本；对焦进度保留。
    pub fn set_detail(&mut self, detail: Detail) {
        if self.detail != detail {
            self.detail = detail;
            self.sheets = None;
        }
    }

    /// 虚化 `shot`，返回结果。
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        shot: &Shot<'_>,
    ) -> TextureView {
        let [width, height] = shot.size.map(|v| v.max(1) as f32);
        let half = self.detail.size(shot.size);
        let adapt = if self.focused {
            1. - (-FOCUS_PER_SECOND * shot.delta_ms.max(0.) / 1000.).exp()
        } else {
            1.
        };
        let values = [
            NEAR,
            shot.far,
            APERTURE * shot.open[0] * shot.amount,
            WIDEST * shot.amount,
            adapt,
            self.detail.samples.clamp(1, Detail::BEST.samples) as f32,
            1. / half[1] as f32,
            width / height,
            APERTURE * shot.open[1] * shot.amount,
            1. / shot.closest.max(NEAR),
            shot.focus.map_or(-1., |d| 1. / d.max(NEAR)),
            f32::from(self.pupil.is_some()),
        ];
        queue.write_buffer(&self.values, 0, bytemuck::cast_slice(&values));
        if self.sheets.as_ref().is_none_or(|s| s.size != shot.size) {
            self.sheets = Some(Sheets {
                size: shot.size,
                half: sheet(device, "blur half", half, WIDE),
                behind: sheet(device, "blur behind", half, WIDE),
                front: sheet(device, "blur front", half, WIDE),
                result: sheet(device, "blur result", shot.size, WIDE),
            });
        }
        let load = if self.focused {
            LoadOp::Load
        } else {
            LoadOp::Clear(Color::BLACK)
        };
        self.focused = true;
        let clear = LoadOp::Clear(Color::BLACK);
        let blank = &self.blank;
        let none = [blank, blank];
        let Some(s) = &self.sheets else {
            return shot.color.clone();
        };
        let mut run = |pipeline, image, focus, layers, to: &[&TextureView], load| {
            let group = self.group(device, (image, shot.depth), focus, layers);
            pass(encoder, pipeline, &group, to, load);
        };
        run(&self.measure, blank, blank, none, &[&self.focus], load);
        run(&self.half, shot.color, &self.focus, none, &[&s.half], clear);
        let layers = [&s.behind, &s.front];
        run(&self.gather, &s.half, blank, none, &layers, clear);
        let done = [&s.result];
        run(&self.lay, shot.color, &self.focus, layers, &done, clear);
        s.result.clone()
    }
}

#[cfg(test)]
mod tests;
