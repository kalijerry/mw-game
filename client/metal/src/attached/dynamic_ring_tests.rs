//! `DynamicRing` 与 `attached.wgsl` 的白盒单测与 `RG16Float` 运动矢量离屏回读验证。

use std::ptr::NonNull;

use glam::{DVec3, Vec3};
use mw_scene::scene::Frame;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCompareFunction, MTLDepthStencilDescriptor, MTLDevice, MTLOrigin, MTLRenderCommandEncoder,
    MTLResourceOptions, MTLSize, MTLTexture,
};

use super::dynamic_ring::{next_ring_slot, pack_dynamic_meshes, DynamicRing, INIT_VERTEX_CAP};
use super::gpu::ATTACHED_WGSL;
use super::mesh::{bind_attached_fragment_resources, ATTACHED_BINDINGS};
use crate::device::MetalDevice;
use crate::origin::{Coord, RenderOrigin, CHUNK_EDGE};
use crate::scene::{SceneEnv, SceneUniforms};
use crate::shader::{compile_library, compile_wgsl_with_bindings};
use crate::shadow::ShadowPass;
use crate::targets::{CameraHistory, Targets};
use crate::tiles::TileArray;
use crate::types::FogConfig;

fn quad_mesh(key: [Coord; 3], x_off: f32, z: f32) -> ChunkMesh {
    let mk = |x: f32, y: f32| ChunkVertex {
        pos: [x + x_off, y, z],
        normal: 4,
        u: 0,
        v: 0,
        tile: 0,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    };
    ChunkMesh {
        key,
        revision: 1,
        opaque: MeshPart {
            vertices: vec![mk(-1.0, -1.0), mk(1.0, -1.0), mk(1.0, 1.0), mk(-1.0, 1.0)],
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    }
}

fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) as u32) << 31;
    let exp = ((bits >> 10) & 0x1f) as u32;
    let frac = (bits & 0x03ff) as u32;
    if exp == 0 {
        if frac == 0 {
            return f32::from_bits(sign);
        }
        let (mut f, mut e) = (frac, 127i32 - 14);
        while (f & 0x0400) == 0 {
            f <<= 1;
            e -= 1;
        }
        f32::from_bits(sign | ((e as u32) << 23) | ((f & 0x03ff) << 13))
    } else if exp == 31 {
        f32::from_bits(sign | (0xff << 23) | (frac << 13))
    } else {
        f32::from_bits(sign | ((exp + 127 - 15) << 23) | (frac << 13))
    }
}

fn readback_motion(
    dev: &MetalDevice,
    tex: &ProtocolObject<dyn objc2_metal::MTLTexture>,
) -> Vec<[f32; 2]> {
    let (w, h) = (tex.width(), tex.height());
    let row_bytes = (w * 4).div_ceil(256) * 256;
    let total = row_bytes * h;
    let buf = dev
        .raw
        .newBufferWithLength_options(total, MTLResourceOptions::StorageModeShared)
        .expect("staging buf");
    let cmd = dev.queue.commandBuffer().expect("cmd");
    let blit = cmd.blitCommandEncoder().expect("blit");
    // SAFETY: 目标缓冲按 256 字节对齐分配且覆盖完整 `RG16Float` 纹理。
    unsafe {
        blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
            tex, 0, 0, MTLOrigin { x: 0, y: 0, z: 0 }, MTLSize { width: w, height: h, depth: 1 }, &buf, 0, row_bytes, total,
        );
    }
    blit.endEncoding();
    cmd.commit();
    cmd.waitUntilCompleted();
    // SAFETY: GPU 回读已完成，共享缓冲可读。
    let raw = unsafe { std::slice::from_raw_parts(buf.contents().as_ptr() as *const u8, total) };
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &raw[y * row_bytes..y * row_bytes + w * 4];
        for px in row.chunks_exact(4) {
            let rx = f16_to_f32(u16::from_le_bytes([px[0], px[1]]));
            let ry = f16_to_f32(u16::from_le_bytes([px[2], px[3]]));
            out.push([rx, ry]);
        }
    }
    out
}

#[test]
fn ring_rotates_reuses_and_grows_twofold() {
    let mut idx = 0;
    let seq: Vec<usize> = (0..6)
        .map(|_| {
            idx = next_ring_slot(idx);
            idx
        })
        .collect();
    assert_eq!(seq, vec![1, 2, 0, 1, 2, 0]);

    let dev = MetalDevice::open(None).expect("metal device");
    let lib = compile_library(&dev.raw, ATTACHED_WGSL, &ATTACHED_BINDINGS).expect("compile");
    let mut ring = DynamicRing::new(&dev, &lib).expect("dynamic ring");
    let initial_ptrs = ring.debug_info().2.map(|x| x.1);
    let origin = RenderOrigin::default();

    // 连续 4 帧（跨过 3 槽回绕）尺寸未超初始容量时不得重新分配缓冲。
    for i in 0..4 {
        ring.set_staged(&[quad_mesh([0, 0, 0], i as f32 * 0.25, -4.0)]);
        ring.prepare(&dev.raw, origin).expect("prepare");
        let (curr, prev, info) = ring.debug_info();
        assert_eq!(curr, Some((i + 1) % 3));
        assert_eq!(info.map(|x| x.0), [INIT_VERTEX_CAP; 3]);
        assert_eq!(prev, if i == 0 { curr } else { Some(i % 3) });
    }
    assert_eq!(ring.debug_info().2.map(|x| x.1), initial_ptrs);

    // 超过 4096 顶点容量时应按 2 倍扩容。
    let big_verts: Vec<ChunkVertex> = (0..4100)
        .map(|i| ChunkVertex {
            pos: [i as f32 * 0.01, 0.0, -4.0],
            ..quad_mesh([0, 0, 0], 0.0, 0.0).opaque.vertices[0]
        })
        .collect();
    let big_mesh = ChunkMesh {
        key: [0, 0, 0],
        revision: 2,
        opaque: MeshPart {
            vertices: big_verts,
            indices: vec![0, 1, 2],
        },
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    };
    ring.set_staged(&[big_mesh]);
    ring.prepare(&dev.raw, origin).expect("grow prepare");
    let (curr, prev, info) = ring.debug_info();
    assert_eq!(prev, curr, "顶点数变更帧必须回退为本帧槽位");
    assert_eq!(info[curr.unwrap()].0, INIT_VERTEX_CAP * 2);
}

#[test]
fn attached_wgsl_explicit_bindings_compile_and_large_coords_stay_exact() {
    let msl =
        compile_wgsl_with_bindings(ATTACHED_WGSL, &ATTACHED_BINDINGS).expect("explicit naga msl");
    assert!(msl.msl_name("vs_dynamic").is_some());
    assert!(msl.msl_name("vs_space").is_some());
    assert!(msl.msl_name("vs_part").is_some());
    assert!(msl.msl_name("fs_attached_opaque").is_some());
    assert!(msl.source.contains("texture(4)"));
    assert!(msl.source.contains("buffer(4)"));
    assert!(msl.source.contains("attribute(12)"));

    for target in [99_900_000_000_i64, -99_900_000_000_i64] {
        let eye = DVec3::new(target as f64 + 0.5, 4.0, -target as f64 - 0.5);
        let origin = RenderOrigin::default().follow(eye).expect("rebase");
        let key = [
            target.div_euclid(CHUNK_EDGE),
            0,
            (-target).div_euclid(CHUNK_EDGE),
        ];
        let mut mesh = quad_mesh(key, 0.375, 0.25);
        mesh.opaque.vertices[0].pos = [0.375, 1.25, 0.25];
        let (verts, indices) = pack_dynamic_meshes(&[mesh], origin);
        assert_eq!(indices.len(), 6);
        let [ox, oz] = origin.blocks();
        let ex = (i128::from(key[0]) * i128::from(CHUNK_EDGE) - i128::from(ox)) as f32 + 0.375;
        let ez = (i128::from(key[2]) * i128::from(CHUNK_EDGE) - i128::from(oz)) as f32 + 0.25;
        assert_eq!(verts[0].position, [ex, 1.25, ez]);
    }
}

#[test]
fn motion_vector_nonzero_on_move_and_zero_on_count_or_origin_change() {
    let dev = MetalDevice::open(None).expect("metal device");
    let lib = compile_library(&dev.raw, ATTACHED_WGSL, &ATTACHED_BINDINGS).expect("compile");
    let mut ring = DynamicRing::new(&dev, &lib).expect("ring");
    let tiles = TileArray::fallback_white(&dev.raw).expect("tiles");
    let shadow = ShadowPass::new(&dev).expect("shadow");
    let size = [64u32, 64u32];
    let targets = Targets::new(&dev.raw, size, size).expect("targets");
    let ds = MTLDepthStencilDescriptor::new();
    ds.setDepthCompareFunction(MTLCompareFunction::Less);
    ds.setDepthWriteEnabled(true);
    let depth = dev.raw.newDepthStencilStateWithDescriptor(&ds).expect("ds");
    let mut history = CameraHistory::default();

    let mut run = |meshes: &[ChunkMesh], eye: DVec3, origin: RenderOrigin| -> (f32, usize) {
        ring.set_staged(meshes);
        ring.prepare(&dev.raw, origin).expect("prepare");
        let frame = Frame {
            eye,
            forward: Vec3::NEG_Z,
            up: Vec3::Y,
            seconds: 1.0,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 65.0,
            far: 120.0,
        };
        let step = history.step(&frame, origin, size, size, false);
        let sky = SceneUniforms::resolve_sky(0.5, None);
        let env = SceneEnv {
            light_vp: shadow.light_vp(),
            shadow_params: [0.0; 4],
            weather_params: [0.0; 4],
            water_params: [0.0; 4],
            cloud_params: [0.0; 4],
        };
        let uniforms = SceneUniforms::build(&step, 1.0, sky, FogConfig::default(), &env);
        let pass_desc = crate::backend::make_scene_pass_for_test(&targets, true, false);
        let cmd = dev.queue.commandBuffer().expect("cmd");
        let enc = cmd
            .renderCommandEncoderWithDescriptor(&pass_desc)
            .expect("enc");
        let ub = bytemuck::bytes_of(&uniforms);
        // SAFETY: `ub` 为 544 字节有效常量数据，绑定到 `SceneUniforms` 槽 0。
        unsafe {
            let ptr = NonNull::new_unchecked(ub.as_ptr() as *mut std::ffi::c_void);
            enc.setVertexBytes_length_atIndex(ptr, ub.len(), 0);
            enc.setFragmentBytes_length_atIndex(ptr, ub.len(), 0);
        }
        bind_attached_fragment_resources(&enc, &tiles, shadow.texture(), origin, [0.0; 4]);
        ring.encode(&enc, &depth);
        enc.endEncoding();
        cmd.commit();
        cmd.waitUntilCompleted();
        let mv = readback_motion(&dev, &targets.scene_motion);
        let max_abs = mv
            .iter()
            .fold(0.0f32, |m, p| m.max(p[0].abs()).max(p[1].abs()));
        let nz = mv
            .iter()
            .filter(|p| p[0].abs() > 1e-3 || p[1].abs() > 1e-3)
            .count();
        (max_abs, nz)
    };

    let o0 = RenderOrigin::default();
    let eye0 = DVec3::new(0.0, 0.0, 4.0);
    let (m0, nz0) = run(&[quad_mesh([0, 0, 0], -0.5, 0.0)], eye0, o0);
    assert_eq!(nz0, 0, "首帧 motion 必须为零 (max={m0})");

    let (m1, nz1) = run(&[quad_mesh([0, 0, 0], 0.5, 0.0)], eye0, o0);
    assert!(
        nz1 > 100 && m1 > 0.05,
        "连续移动帧应产生显著非零 motion (max={m1}, nz={nz1})"
    );

    let (m2, nz2) = run(
        &[
            quad_mesh([0, 0, 0], 0.5, 0.0),
            quad_mesh([0, 0, 0], 2.0, 0.0),
        ],
        eye0,
        o0,
    );
    assert_eq!(nz2, 0, "顶点数变化帧应退回零 motion (max={m2})");

    let eye1 = DVec3::new(8192.0, 0.0, 4.0);
    let o1 = o0.follow(eye1).expect("rebase");
    let shifted_key = [8192 / CHUNK_EDGE, 0, 0];
    let (m3, _) = run(&[quad_mesh(shifted_key, 0.0, 0.0)], eye1, o1);
    let verts = ring.debug_curr_vertices();
    assert_eq!(
        verts[0].position[0], -1.0,
        "原点切换帧顶点必须已按新原点减偏移"
    );
    let (curr, prev, _) = ring.debug_info();
    assert_eq!(prev, curr, "原点切换帧必须回退绑定本帧槽位");
    assert!(m3.is_finite());
}
