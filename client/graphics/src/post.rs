//! 窗口分辨率上的后处理：泛光、自动曝光和色调映射，把线性亮度的场景写到窗口。
//!
//! 只依赖一张线性颜色的输入贴图，不关心它来自哪一档光影、有没有经过超分。
use crate::pipeline::Output;
use crate::targets::{self, WIDE};
use wgpu::*;

pub(crate) mod analog;
pub(crate) mod blur;
pub(crate) mod grade;
pub(crate) mod look;
mod parts;
pub(crate) mod shutter;
pub(crate) mod warp;
pub(crate) use parts::fill;
use parts::layout;
mod draw;
mod shade;
#[cfg(test)]
use draw::level_sizes;
pub(crate) use shade::Shade;

/// 曝光贴图的格式，1×1。
pub const EXPOSURE: TextureFormat = TextureFormat::R16Float;
/// 光晕叠加几级。
const LEVELS: usize = 5;
/// 光晕最细一级的高度，像素。各种窗口都从这一级叠起，光晕占画面的比例才一样宽。
const GLOW_HEIGHT: u32 = 270;
/// 贴图边长上限，只有极扁的窗口才碰得到。
const WIDEST: u32 = 4096;
/// 适应快慢：每秒向新曝光靠近的速率。
const ADAPT_PER_SECOND: f32 = 1.6;

/// 后处理的选择。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 光晕强度，0 关闭。
    pub bloom: f32,
    /// 自动曝光；关闭时曝光恒为 1。
    pub metering: bool,
    /// 最高档的写法：带趾部和高光滚降的曲线、更宽的曝光范围、不设门槛的光晕。
    pub film: bool,
    /// 曝光补偿，单位是档。
    pub exposure: f32,
    /// 停在已经测得的曝光上；还没测过时先测一次。
    pub locked: bool,
    /// 暗角，0 到 1。
    pub vignette: f32,
    /// 物理相机曝光三角、测光模式、直方图与滤镜。
    pub camera: crate::camera_opt::CameraExposure,
}

impl Look {
    pub(crate) fn glow(strength: f32, enabled: bool) -> f32 {
        let glow = if strength > 0. {
            strength
        } else {
            f32::from(enabled)
        };
        glow * Self::default().bloom
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            bloom: 0.5,
            metering: true,
            film: false,
            exposure: 0.,
            locked: false,
            vignette: 0.,
            camera: crate::camera_opt::CameraExposure::default(),
        }
    }
}

/// 随窗口尺寸重建的光晕贴图，尺寸见 [`level_sizes`]。
struct Glow {
    size: [u32; 2],
    views: Vec<TextureView>,
    /// 前几级只负责把大窗口平稳缩小，不参与叠加。
    lead: usize,
}

pub struct Post {
    window: TextureFormat,
    layout: BindGroupLayout,
    sampler: Sampler,
    look: Buffer,
    first: RenderPipeline,
    down: RenderPipeline,
    up: RenderPipeline,
    meter: RenderPipeline,
    finish: RenderPipeline,
    exposure: Texture,
    exposure_view: TextureView,
    /// 绑定布局要求每个槽都有贴图，用不到的槽放它。
    blank: TextureView,
    glow: Option<Glow>,
    adapted: bool,
    /// 这个世界测过光没有，曝光锁定时据此保持原值。
    measured: bool,
    pub(crate) shutter: shutter::Integration,
    last_look: Look,
    last_gain: f32,
    saved_lut: Option<look::CubeLut>,
    lut_dirty: bool,
    lut_revision: u64,
    extra_glow: bool,
    /// 景深，打开时才建。
    pub(crate) blur: Option<blur::Blur>,
    /// 光学镜头畸变/鱼眼/TAA 重建，启用光学镜头时才建。
    pub(crate) warp: Option<warp::Warp>,
    /// 画面风格与 3D LUT 增强合成，非中性时才建。
    pub(crate) look_pass: Option<look::LookPass>,
}

pub(crate) const SOURCE: &str = concat!(
    include_str!("post.wgsl"),
    include_str!("post/camera_meter.wgsl")
);

impl Post {
    pub fn new(device: &Device, queue: &Queue, window: TextureFormat) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("post"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let layout = layout(device);
        let pipelines = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str, format, blend| {
            let constants = [("to_linear", f64::from(u8::from(window.is_srgb())))];
            let options = || PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            };
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipelines),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: options(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: options(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let add = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        let sum = BlendState {
            color: add,
            alpha: add,
        };
        let one = |label, format| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
            #[cfg(test)]
            let usage = usage | TextureUsages::COPY_SRC;
            targets::texture(device, label, [1, 1], output, targets::readable(usage))
        };
        let exposure = one("exposure", EXPOSURE);
        init_exposure(queue, &exposure);
        Self {
            window,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            look: device.create_buffer(&BufferDescriptor {
                label: Some("look"),
                size: 64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            first: make("first", WIDE, None),
            down: make("down", WIDE, None),
            up: make("up", WIDE, Some(sum)),
            meter: make("meter", EXPOSURE, Some(BlendState::ALPHA_BLENDING)),
            finish: make("finish", window, None),
            exposure_view: exposure.create_view(&Default::default()),
            exposure,
            blank: one("blank", WIDE).create_view(&Default::default()),
            glow: None,
            adapted: false,
            measured: false,
            shutter: Default::default(),
            last_look: Look::default(),
            last_gain: 1.0,
            saved_lut: None,
            lut_dirty: false,
            lut_revision: 0,
            extra_glow: false,
            blur: None,
            warp: None,
            look_pass: None,
            layout,
        }
    }

    /// 缓存 3D LUT；在下一帧需要 `LookPass` 时按需上传，`None` 恢复单位表。
    #[cfg(test)]
    pub fn set_cube_lut(&mut self, lut: Option<look::CubeLut>) {
        if lut.is_none() && self.saved_lut.is_none() {
            return;
        }
        self.saved_lut = lut;
        self.lut_dirty = true;
        self.lut_revision = self.lut_revision.wrapping_add(1);
    }

    pub(crate) fn sync_cube_lut(&mut self, rev: u64, lut: Option<&look::CubeLut>) {
        if self.lut_revision != rev {
            self.lut_revision = rev;
            // 拖动调色控件也会同步风格。表内容不变时避免复制与重新上传三维贴图。
            if self.saved_lut.as_ref() != lut {
                self.saved_lut = lut.cloned();
                self.lut_dirty = true;
            }
        }
    }

    pub(crate) fn set_extra_glow(&mut self, on: bool) {
        self.extra_glow = on;
    }

    /// 1×1 的曝光值。超分读上一帧的就够。
    pub fn exposure(&self) -> &Texture {
        &self.exposure
    }

    /// 超分在测光前读取上一帧的曝光，换世界时也要把这张贴图恢复到初值。
    pub fn begin_world(&mut self, queue: &Queue) {
        if self.adapted {
            init_exposure(queue, &self.exposure);
        }
        self.shutter.reset();
        self.measured = false;
        self.reset();
    }

    /// 下一帧直接按当前画面测光和对焦，不慢慢适应。
    pub fn reset(&mut self) {
        self.adapted = false;
        if let Some(b) = &mut self.blur {
            b.reset();
        }
        if let Some(w) = &mut self.warp {
            w.reset();
        }
    }
}

/// 第一帧还没测过光，超分先读到 1（半精度）。
fn init_exposure(queue: &Queue, exposure: &Texture) {
    queue.write_texture(
        exposure.as_image_copy(),
        &0x3c00u16.to_le_bytes(),
        TexelCopyBufferLayout::default(),
        exposure.size(),
    );
}

#[cfg(test)]
mod tests;
