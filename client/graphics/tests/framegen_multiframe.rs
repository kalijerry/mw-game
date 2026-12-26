//! 同一命令缓冲中的各相位须独立外推，后一张不能改写前一张的参数。
use mw_graphics::framegen::{Extrapolator, FrameGenerator, GenerateInputs};
use wgpu::*;

const SIZE: Extent3d = Extent3d {
    width: 64,
    height: 8,
    depth_or_array_layers: 1,
};
const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const PIXELS: usize = (SIZE.width * SIZE.height) as usize;
const FRAME_BYTES: u64 = PIXELS as u64 * 4;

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

fn input(device: &Device, queue: &Queue, format: TextureFormat, bytes: &[u8]) -> Texture {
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
        bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes.len() as u32 / SIZE.height),
            rows_per_image: None,
        },
        SIZE,
    );
    tex
}

fn pixel(x: u32, y: u32) -> [u8; 4] {
    [x as u8 * 4, y as u8 * 31, 0, 255]
}

fn check(device: &Device, queue: &Queue, mut generator: Extrapolator, offsets: &[u32]) {
    assert_eq!(generator.max_generated(), offsets.len());
    let colors: Vec<u8> = (0..SIZE.height)
        .flat_map(|y| (0..SIZE.width).flat_map(move |x| pixel(x, y)))
        .collect();
    let color = input(device, queue, FORMAT, &colors);
    let depth = input(
        device,
        queue,
        TextureFormat::Depth16Unorm,
        bytemuck::cast_slice(&[32768u16; PIXELS]),
    );
    // 整屏向右每真实帧平移 12 像素。运动指向上一帧，-12/64 的半精度编码是 0xb200。
    let motion = input(
        device,
        queue,
        TextureFormat::Rg16Float,
        bytemuck::cast_slice(&[[0xb200u16, 0]; PIXELS]),
    );
    let color_view = color.create_view(&Default::default());
    let depth_view = depth.create_view(&Default::default());
    let motion_view = motion.create_view(&Default::default());
    let result = device.create_buffer(&BufferDescriptor {
        label: None,
        size: FRAME_BYTES * offsets.len() as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    for phase in 0..offsets.len() {
        let out = texture(
            device,
            FORMAT,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        );
        let view = out.create_view(&Default::default());
        let inputs = GenerateInputs {
            color: &color_view,
            color_texture: &color,
            depth: &depth_view,
            depth_texture: &depth,
            motion: &motion_view,
            motion_texture: &motion,
            out_texture: &out,
            render: [SIZE.width, SIZE.height],
            display: [SIZE.width, SIZE.height],
            ahead: (phase + 1) as f32 / (offsets.len() + 1) as f32,
            delta_ms: 16.,
            near: 0.1,
            far: 100.,
            fovy: 1.,
            aspect: 8.,
            jitter: [0.; 2],
            reset: false,
            format: FORMAT,
        };
        if phase == 0 {
            assert!(generator
                .record_phase(device, queue, &mut encoder, &inputs, &view, offsets.len())
                .is_err());
        }
        assert!(generator
            .record_phase(device, queue, &mut encoder, &inputs, &view, phase)
            .unwrap()
            .is_none());
        encoder.copy_texture_to_buffer(
            out.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &result,
                layout: TexelCopyBufferLayout {
                    offset: FRAME_BYTES * phase as u64,
                    bytes_per_row: Some(SIZE.width * 4),
                    rows_per_image: None,
                },
            },
            SIZE,
        );
    }
    // 必须一次提交，分次提交测不出队列写入覆盖同一份参数的问题。
    queue.submit([encoder.finish()]);
    result.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = result.slice(..).get_mapped_range();
    for (phase, &dx) in offsets.iter().enumerate() {
        for y in 0..SIZE.height {
            // 仅核对有真实来源的像素，左侧缺失区域交给补洞用例。
            for x in dx..SIZE.width {
                let at = phase * FRAME_BYTES as usize + ((y * SIZE.width + x) * 4) as usize;
                assert_eq!(
                    &bytes[at..at + 4],
                    pixel(x - dx, y),
                    "phase={phase}, dx={dx}, x={x}, y={y}"
                );
            }
        }
    }
}

#[test]
fn phases_keep_distinct_motion_offsets_in_one_submission() {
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
    check(&device, &queue, Extrapolator::new(&device), &[6]);
    check(
        &device,
        &queue,
        Extrapolator::with_factor(&device, 3),
        &[4, 8],
    );
    check(
        &device,
        &queue,
        Extrapolator::with_factor(&device, 4),
        &[3, 6, 9],
    );
}
