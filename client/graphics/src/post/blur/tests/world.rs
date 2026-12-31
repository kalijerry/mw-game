//! 直接画后处理，绕开离屏截图时每帧都有的重置，复现窗口连续绘制的历史。
use super::{full, Blur, Detail, Shot, FAR};
use crate::post::Look;
use crate::voxel::{pack::ShaderPack, textures::TileSet};
use crate::{capture, Renderer};
use wgpu::*;

#[derive(Debug, PartialEq)]
struct Reading {
    /// 超分在本帧测光前看到的曝光。
    previous: f32,
    /// 对焦距离的倒数。
    focus: f32,
    /// 色调映射后的灰度。
    shown: u8,
}

fn frame(gpu: &mut Renderer, grey: f64, depth: f32) -> Reading {
    let s = &gpu.screen;
    let post = gpu.stage.post.as_mut().unwrap();
    let scene = &gpu.stage.targets.scene.as_ref().unwrap().view;
    let z = &gpu.stage.targets.depth.view;
    let target = capture::texture(&s.device, s.size, s.format);
    let buffer = s.device.create_buffer(&BufferDescriptor {
        label: None,
        size: 12,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let read = |encoder: &mut CommandEncoder, image: &Texture, offset| {
        let to = TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset,
                ..Default::default()
            },
        };
        encoder.copy_texture_to_buffer(image.as_image_copy(), to, Extent3d::default());
    };
    let mut encoder = s.device.create_command_encoder(&Default::default());
    read(&mut encoder, post.exposure(), 0);
    let color = Color {
        r: grey,
        g: grey,
        b: grey,
        a: 1.,
    };
    encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view: scene,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(color),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: z,
            depth_ops: Some(Operations {
                load: LoadOp::Clear(depth),
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    let blur = post
        .blur
        .get_or_insert_with(|| Blur::new(&s.device, Detail::BEST));
    let shot = Shot {
        color: scene,
        depth: z,
        far: FAR,
        open: [1., 0.4],
        closest: 0.,
        focus: None,
        amount: 1.,
        size: s.size,
        delta_ms: 16.,
    };
    let blurred = blur.draw(&s.device, &s.queue, &mut encoder, &shot);
    read(&mut encoder, blur.focus.texture(), 4);
    let look = Look {
        film: true,
        ..Default::default()
    };
    let views = (&blurred, &target.create_view(&Default::default()));
    post.draw(&s.device, &s.queue, &mut encoder, views, s.size, look, 16.);
    read(&mut encoder, &target, 8);
    s.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    s.device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    Reading {
        previous: full(u16::from_le_bytes([bytes[0], bytes[1]])),
        focus: full(u16::from_le_bytes([bytes[4], bytes[5]])),
        shown: bytes[8],
    }
}

#[test]
fn a_reused_world_starts_with_fresh_exposure_and_focus() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    let built = gpu
        .voxel_builder()
        .build(&TileSet::placeholder(4), &ShaderPack::builtin_high())
        .unwrap();
    gpu.install_voxels(built.from_source(7)).unwrap();
    let fresh = frame(&mut gpu, 0.4, 1.);
    assert_eq!(fresh.previous, 1.);
    let adapting = frame(&mut gpu, 0.004, 0.96);

    assert!(gpu.reuse_voxels(7));
    let dark = frame(&mut gpu, 0.004, 0.96);
    assert!(adapting.shown < dark.shown && adapting.focus < dark.focus);

    // 贴图来源不匹配和单独重启超分都要保留当前世界的适应过程。
    assert!(!gpu.reuse_voxels(8));
    gpu.set_upscaler(None);
    let gradual = frame(&mut gpu, 0.4, 1.);
    assert!(gradual.previous > 1. && gradual.shown > fresh.shown);
    assert!(gradual.focus > fresh.focus);

    assert!(gpu.reuse_voxels(7));
    assert_eq!(frame(&mut gpu, 0.4, 1.), fresh);
}
