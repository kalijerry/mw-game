//! 前景横移时，刚露出的区域应延伸背景；运动和深度均经过正式生成管线。
use mw_graphics::framegen::{Extrapolator, FrameGenerator, GenerateInputs};
use wgpu::*;

const SIZE: Extent3d = Extent3d {
    width: 64,
    height: 8,
    depth_or_array_layers: 1,
};
const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

fn texture(device: &Device, format: TextureFormat, usage: TextureUsages) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: SIZE,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn input(device: &Device, queue: &Queue, format: TextureFormat, data: &[u8]) -> Texture {
    let tex = texture(
        device,
        format,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let mut copy = tex.as_image_copy();
    if format.is_depth_stencil_format() {
        copy.aspect = TextureAspect::DepthOnly;
    }
    queue.write_texture(
        copy,
        data,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(data.len() as u32 / SIZE.height),
            rows_per_image: None,
        },
        SIZE,
    );
    tex
}

fn scene(device: &Device, queue: &Queue, generator: &mut Extrapolator, dx: i32) {
    let mut colors = Vec::new();
    let mut depths = Vec::new();
    let mut motions = Vec::new();
    // 半帧平移 4 像素，运动指向上一帧，半精度编码为 ±8/64。最后一例整屏移出。
    let motion: u16 = match dx {
        4 => 0xb000,
        -4 => 0x3000,
        0 => 0,
        _ => 0x4400,
    };
    let outside = dx.abs() > SIZE.width as i32;
    for y in 0..SIZE.height {
        for x in 0..SIZE.width {
            let near = (16..32).contains(&x);
            colors.extend_from_slice(&[if near { 255 } else { 0 }, y as u8 * 31, 0, 255]);
            depths.push(if near { 8192u16 } else { 49152 });
            motions.push([if near || outside { motion } else { 0 }, 0]);
        }
    }
    let color = input(device, queue, FORMAT, &colors);
    let depth = input(
        device,
        queue,
        TextureFormat::Depth16Unorm,
        bytemuck::cast_slice(&depths),
    );
    let vectors = input(
        device,
        queue,
        TextureFormat::Rg16Float,
        bytemuck::cast_slice(&motions),
    );
    let out = texture(
        device,
        FORMAT,
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
    );
    let inputs = GenerateInputs {
        color: &color.create_view(&Default::default()),
        color_texture: &color,
        depth: &depth.create_view(&Default::default()),
        depth_texture: &depth,
        motion: &vectors.create_view(&Default::default()),
        motion_texture: &vectors,
        out_texture: &out,
        render: [SIZE.width, SIZE.height],
        display: [SIZE.width, SIZE.height],
        ahead: 0.5,
        delta_ms: 16.,
        near: 0.1,
        far: 100.,
        fovy: 1.,
        aspect: 8.,
        jitter: [0.; 2],
        reset: false,
        format: FORMAT,
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    let extra = generator
        .record(
            device,
            queue,
            &mut encoder,
            &inputs,
            &out.create_view(&Default::default()),
        )
        .unwrap();
    assert!(extra.is_none());
    let result = device.create_buffer(&BufferDescriptor {
        label: None,
        size: colors.len() as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        out.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &result,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE.width * 4),
                rows_per_image: None,
            },
        },
        SIZE,
    );
    queue.submit([encoder.finish()]);
    result.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let start = if outside { 16 } else { 16 + dx };
    for (i, pixel) in result
        .slice(..)
        .get_mapped_range()
        .chunks_exact(4)
        .enumerate()
    {
        let x = (i as u32 % SIZE.width) as i32;
        let y = (i as u32 / SIZE.width) as u8;
        let red = if (start..start + 16).contains(&x) {
            255
        } else {
            0
        };
        assert_eq!(pixel, [red, y * 31, 0, 255], "dx={dx}, x={x}, y={y}");
    }
}

#[test]
fn moving_foreground_reveals_background_in_both_directions() {
    let instance = Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("没有可用的离屏设备，跳过");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .unwrap();
    let mut generator = Extrapolator::new(&device);
    for dx in [4, -4, 0, -128] {
        scene(&device, &queue, &mut generator, dx);
    }
}
