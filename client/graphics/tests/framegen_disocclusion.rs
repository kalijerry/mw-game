//! 前景横移时，刚露出的区域应延伸背景；运动和深度均经过正式生成管线。
use mw_graphics::framegen::{Extrapolator, FrameGenerator, GenerateInputs};
use wgpu::*;

#[path = "framegen_disocclusion/edge.rs"]
mod edge;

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

fn generate(
    device: &Device,
    queue: &Queue,
    generator: &mut Extrapolator,
    ahead: f32,
    scene: impl Fn(u32, u32) -> ([u8; 4], u16, [u16; 2]),
) -> Vec<u8> {
    let mut colors = Vec::new();
    let mut depths = Vec::new();
    let mut motions = Vec::new();
    for y in 0..SIZE.height {
        for x in 0..SIZE.width {
            let (color, depth, motion) = scene(x, y);
            colors.extend_from_slice(&color);
            depths.push(depth);
            motions.push(motion);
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
        ahead,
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
    let pixels = result.slice(..).get_mapped_range();
    pixels.to_vec()
}

fn scene(device: &Device, queue: &Queue, generator: &mut Extrapolator, dx: i32) {
    // 半帧平移 4 像素，运动指向上一帧，半精度编码为 ±8/64。最后一例整屏移出。
    let motion: u16 = match dx {
        4 => 0xb000,
        -4 => 0x3000,
        0 => 0,
        _ => 0x4400,
    };
    let outside = dx.abs() > SIZE.width as i32;
    let pixels = generate(device, queue, generator, 0.5, |x, y| {
        let near = (16..32).contains(&x);
        (
            [if near { 255 } else { 0 }, y as u8 * 31, 0, 255],
            if near { 8192 } else { 49152 },
            [if near || outside { motion } else { 0 }, 0],
        )
    });
    let start = if outside { 16 } else { 16 + dx };
    for (i, pixel) in pixels.chunks_exact(4).enumerate() {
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

/// 两块平面分别画到指定时刻。红色标明前景，绿色编码行号，蓝色是背景的水平渐变。
fn paint(x: i32, y: i32, dx: i32, dy: i32, bg: i32) -> [u8; 4] {
    if (24..48).contains(&(x - dx)) {
        [255, (y - dy) as u8 * 31, 0, 255]
    } else {
        [0, y as u8 * 31, (x - bg) as u8 * 4, 255]
    }
}

/// 每帧前景斜移 16×4 像素或静止，背景反向移动 8 像素。位移按四分之一帧计。
fn parallax(device: &Device, queue: &Queue, generator: &mut Extrapolator) {
    let mut wrong = 0;
    let mut gradient_error = 0;
    let mut bound = 0;
    for direction in [-1, 1] {
        // 运动指向上一帧。16/64、4/8 和 8/64 的半精度编码分别是 3400、3800 和 3000。
        let sign = if direction > 0 { 0x8000u16 } else { 0 };
        for moving in [true, false] {
            for quarter in 1..=3 {
                let ahead = quarter as f32 / 4.;
                let pixels = generate(device, queue, generator, ahead, |x, y| {
                    let color = paint(x as i32, y as i32, 0, 0, 0);
                    if color[0] == 0 {
                        (color, 49152, [0x3000 | (sign ^ 0x8000), 0])
                    } else if moving {
                        (color, 8192, [0x3400 | sign, 0x3800 | sign])
                    } else {
                        (color, 8192, [0, 0])
                    }
                });
                let dy = if moving { quarter * direction } else { 0 };
                let dx = 4 * dy;
                let bg = -2 * quarter * direction;
                for (i, actual) in pixels.chunks_exact(4).enumerate() {
                    let x = (i as u32 % SIZE.width) as i32;
                    let y = (i as u32 / SIZE.width) as i32;
                    // 移入画面的边缘没有输入，不判定屏幕外的颜色。
                    if !(0..8).contains(&(y - dy)) || !(0..64).contains(&(x - bg)) {
                        continue;
                    }
                    let truth = paint(x, y, dx, dy, bg);
                    wrong += usize::from(actual[..2] != truth[..2]);
                    gradient_error += i32::from(actual[2].abs_diff(truth[2]));
                }
                // 空洞宽 w，若只延伸最近的背景一列，每行渐变误差为 4 × (1 + … + w)。
                let w = (dx - bg).abs();
                bound += (8 - dy.abs()) * 2 * w * (w + 1);
            }
        }
    }
    // 背景左移 1/4 像素，边缘列若线性跨层采样会混入四分之一的前景颜色。
    let fractional = generate(device, queue, generator, 0.5, |x, y| {
        let color = paint(x as i32, y as i32, 0, 0, 0);
        if color[0] == 0 {
            (color, 49152, [0x2000, 0]) // 向右 0.5/64
        } else {
            (color, 8192, [0xb400, 0])
        }
    });
    let bleed = fractional
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, c)| (24..32).contains(&(i % 64)) && c[0] != 0)
        .count();
    println!("亚像素渗色 {bleed} 像素");
    println!("前景或条纹错位 {wrong} 像素，渐变绝对误差 {gradient_error}，延伸边缘上限 {bound}");
    assert_eq!(wrong, 0);
    assert!(gradient_error <= bound);
    assert_eq!(bleed, 0);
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
    parallax(&device, &queue, &mut generator);
    edge::pan(&device, &queue, &mut generator);
}
