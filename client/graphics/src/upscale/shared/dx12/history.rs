//! 分辨率改变时只替换中间贴图与历史，不重新编译管线。
use super::constants::Constants;
use wgpu::{util::DeviceExt, *};

pub(super) struct History {
    pub constants: Constants,
    pub current: usize,
    pub first: bool,
    pub accumulation: [TextureView; 2],
    pub luminance: [TextureView; 2],
    pub history: [TextureView; 2],
    pub color: [TextureView; 2],
    pub intermediate: TextureView,
    pub far: TextureView,
    pub change: TextureView,
    pub locks: TextureView,
    pub masks: TextureView,
    pub levels: TextureView,
    pub mip: [TextureView; 6],
    pub counter: Buffer,
    pub frame: TextureView,
    pub empty: TextureView,
    pub exposure: TextureView,
    pub linear: Sampler,
}

impl History {
    pub fn new(d: &Device, render: [u32; 2], display: [u32; 2]) -> Self {
        use TextureFormat::*;
        let half = render.map(|v| v / 2);
        let make = |label, [width, height]: [u32; 2], format, mip_level_count, usage| {
            d.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | usage,
                view_formats: &[],
            })
        };
        let rw = TextureUsages::STORAGE_BINDING | TextureUsages::COPY_DST;
        let view =
            |name, size, format| make(name, size, format, 1, rw).create_view(&Default::default());
        let pair = |name, size, format| std::array::from_fn(|_| view(name, size, format));
        let levels = make("pyramid", half, Rg16Float, 6, rw);
        let blank = |format| {
            make("default input", [1; 2], format, 1, TextureUsages::empty())
                .create_view(&Default::default())
        };
        Self {
            constants: Constants::default(),
            current: 0,
            first: true,
            accumulation: pair("accumulation", render, R8Unorm),
            luminance: pair("luminance", render, R16Float),
            history: pair("luminance history", render, Rgba16Float),
            color: pair("color history", display, Rgba16Float),
            intermediate: view("depth and instability", render, R16Float),
            far: view("far depth", half, R16Float),
            change: view("shading change", half, R8Unorm),
            locks: view("feature locks", display, R8Unorm),
            masks: view("dilated masks", render, Rgba8Unorm),
            levels: levels.create_view(&Default::default()),
            mip: std::array::from_fn(|n| {
                levels.create_view(&TextureViewDescriptor {
                    base_mip_level: n as u32,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            }),
            counter: d.create_buffer(&BufferDescriptor {
                label: Some("pyramid count"),
                size: 4,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            frame: view("exposure history", [1; 2], Rgba32Float),
            empty: blank(R8Unorm),
            exposure: blank(Rg32Float),
            linear: d.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    pub fn clear(&self, d: &Device, encoder: &mut CommandEncoder) {
        encoder.clear_texture(
            self.accumulation[1 - self.current].texture(),
            &Default::default(),
        );
        let initial = [-1.0f32, 1., 0., 0.];
        let staging = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("reset exposure"),
            contents: bytemuck::cast_slice(&initial),
            usage: BufferUsages::COPY_SRC,
        });
        encoder.copy_buffer_to_texture(
            TexelCopyBufferInfo {
                buffer: &staging,
                layout: Default::default(),
            },
            self.frame.texture().as_image_copy(),
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }
}
