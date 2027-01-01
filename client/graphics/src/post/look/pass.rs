//! `LookPass` 管线与 3D LUT 贴图管理。仅在 [`super::LookSettings::is_neutral`] 为假时按需创建。

use super::{CubeLut, LookSettings};
use crate::post::grade::{GradeSettings, Uniform};
use crate::post::parts::fill;
use wgpu::*;

/// 供 `shader_catalog_tests` 校验的着色器源码。
pub(crate) const SOURCE: &str = concat!(
    include_str!("look.wgsl"),
    include_str!("../grade/grade.wgsl")
);
const GRADE_OFFSET: u64 = 112;

pub(crate) struct LookPass {
    layout: BindGroupLayout,
    sampler: Sampler,
    params: Buffer,
    previous: Option<GradeSettings>,
    pipeline: RenderPipeline,
    lut_view: TextureView,
    lut_domain: ([f32; 3], [f32; 3]),
    custom_lut: bool,
}

impl LookPass {
    pub fn new(device: &Device, queue: &Queue, window: TextureFormat) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("post_look"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let tex_2d = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("post_look"),
            entries: &[
                tex_2d(0),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_2d(3),
                tex_2d(4),
                tex_2d(5),
                BindGroupLayoutEntry {
                    binding: 6,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipe_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("post_look"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let constants = [("to_linear", f64::from(u8::from(window.is_srgb())))];
        let options = || PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        };
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("post_look"),
            layout: Some(&pipe_layout),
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
                entry_point: Some("finish"),
                targets: &[Some(ColorTargetState {
                    format: window,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: options(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let lut_view = upload_lut(device, queue, &CubeLut::identity());
        Self {
            layout,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                address_mode_u: AddressMode::ClampToEdge,
                address_mode_v: AddressMode::ClampToEdge,
                address_mode_w: AddressMode::ClampToEdge,
                ..Default::default()
            }),
            params: device.create_buffer(&BufferDescriptor {
                label: Some("post_look_params"),
                size: GRADE_OFFSET + size_of::<Uniform>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pipeline,
            lut_view,
            lut_domain: ([0.0; 3], [1.0; 3]),
            custom_lut: false,
            previous: None,
        }
    }

    pub fn set_lut(&mut self, device: &Device, queue: &Queue, lut: Option<&CubeLut>) {
        match lut {
            Some(table) => {
                self.lut_view = upload_lut(device, queue, table);
                self.lut_domain = table.domain();
                self.custom_lut = true;
            }
            None if self.custom_lut => {
                self.lut_view = upload_lut(device, queue, &CubeLut::identity());
                self.lut_domain = ([0.0; 3], [1.0; 3]);
                self.custom_lut = false;
            }
            None => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        (image, glow, exposure, light): (&TextureView, &TextureView, &TextureView, &TextureView),
        to: &TextureView,
        base: (f32, bool, f32, f32),
        settings: &LookSettings,
    ) {
        let (bloom, film, gain, vignette) = base;
        let s = settings.clamped();
        if self.previous != Some(s.grade) {
            queue.write_buffer(
                &self.params,
                GRADE_OFFSET,
                bytemuck::cast_slice(&s.grade.uniform()),
            );
            self.previous = Some(s.grade);
        }
        let p = s.effective_params();
        let (dmin, dmax) = self.lut_domain;
        let inv = [
            1.0 / (dmax[0] - dmin[0]).max(1e-5),
            1.0 / (dmax[1] - dmin[1]).max(1e-5),
            1.0 / (dmax[2] - dmin[2]).max(1e-5),
        ];
        let values = [
            bloom.max(0.0),
            f32::from(u8::from(film)),
            gain,
            vignette.clamp(0.0, 1.0),
            // 单独启用调色台时，九项风格参数若全为恒等值，直接跳过风格混合。
            if p == super::LookParams::NEUTRAL {
                0.
            } else {
                s.strength
            },
            s.purkinje,
            s.bloomy_fog,
            s.hdr_mode.as_f32(),
            s.cas_sharpness,
            s.film_grain,
            s.lut_strength,
            0.0,
            p.contrast,
            p.saturation,
            p.vibrance,
            p.temperature,
            p.tint,
            p.shoulder,
            p.shadow_lift,
            p.split_warmth,
            p.bleach,
            dmin[0],
            dmin[1],
            dmin[2],
            inv[0],
            inv[1],
            inv[2],
            0.0,
        ];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&values));
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("post_look"),
            layout: &self.layout,
            entries: &[
                entry(0, BindingResource::TextureView(image)),
                entry(1, BindingResource::Sampler(&self.sampler)),
                entry(2, self.params.as_entire_binding()),
                entry(3, BindingResource::TextureView(glow)),
                entry(4, BindingResource::TextureView(exposure)),
                entry(5, BindingResource::TextureView(light)),
                entry(6, BindingResource::TextureView(&self.lut_view)),
            ],
        });
        fill(
            encoder,
            &self.pipeline,
            &group,
            to,
            LoadOp::Clear(Color::BLACK),
        );
    }
}

fn upload_lut(device: &Device, queue: &Queue, lut: &CubeLut) -> TextureView {
    let dim = lut.dim() as u32;
    let tex = device.create_texture(&TextureDescriptor {
        label: Some("post_look_lut"),
        size: Extent3d {
            width: dim,
            height: dim,
            depth_or_array_layers: dim,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let bytes = lut.to_rgba8();
    queue.write_texture(
        tex.as_image_copy(),
        &bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(dim * 4),
            rows_per_image: Some(dim),
        },
        Extent3d {
            width: dim,
            height: dim,
            depth_or_array_layers: dim,
        },
    );
    tex.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D3),
        ..Default::default()
    })
}
