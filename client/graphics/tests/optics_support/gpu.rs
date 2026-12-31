//! 把合成输入传上显卡、把结果读回来。
use super::{Image, Rig};
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::*;

/// 半精度，只处理测试里会出现的数。
pub fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 112;
    if v.is_nan() {
        0x7e00
    } else if e >= 31 {
        sign | 0x7c00
    } else if e <= 0 {
        sign
    } else {
        sign | ((e as u16) << 10) | ((b >> 13) & 0x3ff) as u16
    }
}

pub fn unhalf(h: u16) -> f32 {
    let sign = if h & 0x8000 == 0 { 1. } else { -1. };
    let e = i32::from((h >> 10) & 0x1f);
    let m = f32::from(h & 0x3ff) / 1024.;
    sign * match e {
        0 => m * 2f32.powi(-14),
        31 if m == 0. => f32::INFINITY,
        31 => f32::NAN,
        _ => (1. + m) * 2f32.powi(e - 15),
    }
}

fn upload(rig: &Rig, size: [u32; 2], format: TextureFormat, data: &[u8]) -> TextureView {
    let desc = TextureDescriptor {
        label: None,
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    let texture =
        rig.device
            .create_texture_with_data(&rig.queue, &desc, TextureDataOrder::LayerMajor, data);
    texture.create_view(&Default::default())
}

pub(super) fn color_texture(rig: &Rig, size: [u32; 2], data: &[[f32; 3]]) -> TextureView {
    let texels: Vec<u16> = data
        .iter()
        .flat_map(|c| [half(c[0]), half(c[1]), half(c[2]), half(1.)])
        .collect();
    let bytes = bytemuck::cast_slice(&texels);
    upload(rig, size, TextureFormat::Rgba16Float, bytes)
}

pub(super) fn exposure_texture(rig: &Rig, value: f32) -> TextureView {
    let bytes = half(value).to_le_bytes();
    upload(rig, [1, 1], TextureFormat::R16Float, &bytes)
}

/// 天空是 1，墙是 0.5。
pub fn depth_texture(rig: &Rig, size: [u32; 2], walls: &[[f32; 4]]) -> TextureView {
    let mut body = String::new();
    for [l, t, r, b] in walls {
        body += &format!(
            "if uv.x >= {l:?} && uv.x < {r:?} && uv.y >= {t:?} && uv.y < {b:?} {{ return 0.5; }}\n"
        );
    }
    let source = format!(
        "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
            return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
        }}
        @fragment fn fs(@builtin(position) p: vec4<f32>) -> @builtin(frag_depth) f32 {{
            let uv = p.xy / vec2<f32>({:?}, {:?});
            {body} return 1.0;
        }}",
        size[0] as f32, size[1] as f32
    );
    let device = &rig.device;
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    });
    let texture = device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Depth32Float,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: None,
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    }
    rig.queue.submit([encoder.finish()]);
    view
}

/// 读回一张 `Rgba16Float` 的第 0 级。
pub fn read(rig: &Rig, texture: &Texture) -> Image {
    let size = [texture.width(), texture.height()];
    let row = (size[0] * 8).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = rig.device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(row * size[1]),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = rig.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
    rig.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    rig.device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let mut image = Image::new(size, [0.; 3]);
    for (i, px) in image.data.iter_mut().enumerate() {
        let (x, y) = (i as u32 % size[0], i as u32 / size[0]);
        let at = (y * row + x * 8) as usize;
        *px = [0, 2, 4].map(|c| unhalf(u16::from_le_bytes([bytes[at + c], bytes[at + c + 1]])));
    }
    image
}
