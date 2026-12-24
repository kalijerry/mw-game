//! B1/B2/B3 核心基线集成测试：64 位远坐标、ChunkMesh + TileSet、昼夜雾/moving/线框、异步截图与 GpuInfo 映射。
use glam::{DVec3, Vec3};
use mw_metal::{FogConfig, Renderer, TileSet, CHUNK_EDGE};
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

use crate::helpers::{make_hud, read_png_rgba, temp_path};

fn solid_tile(rgba: [u8; 4], size: u32) -> Vec<u8> {
    rgba.into_iter()
        .cycle()
        .take((size * size * 4) as usize)
        .collect()
}

fn quad_scene_part(z: f32, tile: u16) -> MeshPart {
    let mk = |x: f32, y: f32, u: u8, v: u8| ChunkVertex {
        pos: [x, y, z],
        normal: 4, // +Z
        u,
        v,
        tile,
        block_light: 120,
        sky_light: 255,
        ao: 0,
        flags: 0,
    };
    MeshPart {
        vertices: vec![
            mk(0.0, 0.0, 0, 1),
            mk(4.0, 0.0, 1, 1),
            mk(4.0, 4.0, 1, 0),
            mk(0.0, 4.0, 0, 0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

#[test]
fn test_6_far_coord_chunk_mesh_and_tileset_render() {
    let size = [320, 240];
    let mut renderer = Renderer::offscreen(size).expect("创建 Metal 渲染器失败");
    // 2 层 4x4 纹理：层 0 纯红不透明，层 1 纯蓝半透明。
    let tiles = TileSet::new(
        4,
        vec![
            solid_tile([240, 30, 30, 255], 4),
            solid_tile([30, 90, 245, 160], 4),
        ],
    );
    renderer.set_tiles(&tiles).expect("上传 TileSet 失败");
    assert_eq!(renderer.tile_count(), 2);

    // 远超 i32::MAX 的世界坐标（> 100 亿格）。
    let base_chunk_x = 10_000_000_000_i64.div_euclid(CHUNK_EDGE);
    let base_chunk_z = -10_000_000_000_i64.div_euclid(CHUNK_EDGE);
    let key = [base_chunk_x, 0, base_chunk_z];
    let mesh = ChunkMesh {
        key,
        revision: 1,
        opaque: quad_scene_part(2.0, 0),
        translucent: quad_scene_part(3.0, 1),
        lamps: vec![],
    };
    assert!(renderer.upload_chunk_mesh(&mesh));
    // 相同修订号必须被拒绝。
    assert!(!renderer.upload_chunk_mesh(&mesh));
    assert_eq!(renderer.world_chunk_count(), 1);

    let eye = DVec3::new(
        (key[0] * CHUNK_EDGE) as f64 + 2.0,
        2.0,
        (key[2] * CHUNK_EDGE) as f64 + 8.0,
    );
    let moving = [Cube {
        center: [eye.x + 3.0, eye.y, eye.z - 6.0],
        size: [1.5, 1.5, 1.5],
        color: 0x33dd44,
        glow: 0.4,
    }];
    let frame = Frame {
        eye,
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        seconds: 0.5,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &moving,
        fov: 65.0,
        far: 180.0,
    };

    let png_path = temp_path("far-coord-tileset").with_extension("png");
    let (ctx, out) = make_hud(size, false);
    let stats = renderer
        .draw(&frame, &ctx, out, Some(&png_path))
        .expect("远坐标绘制失败");
    assert_eq!(stats.world_chunks_drawn, 1);
    assert_eq!(stats.translucent_triangles, 2);
    assert_eq!(stats.moving_cubes_drawn, 1);
    assert_eq!(stats.cubes_drawn, 1);
    assert!(renderer.render_origin().blocks()[0] > i32::MAX as i64);

    let (_, _, rgba) = read_png_rgba(&png_path);
    let mut blended_or_red = 0usize;
    let mut green_moving = 0usize;
    for px in rgba.chunks_exact(4) {
        if px[0] > 100 && px[2] > 60 {
            blended_or_red += 1;
        }
        if px[1] > px[0].saturating_add(40) && px[1] > px[2].saturating_add(40) {
            green_moving += 1;
        }
    }
    assert!(
        blended_or_red > 500,
        "远坐标 ChunkMesh 不透明红层+半透明蓝层应可见混合像素 (实际 {blended_or_red})"
    );
    assert!(
        green_moving > 150,
        "moving 绿色立方体应可见 (实际 {green_moving})"
    );
    let _ = std::fs::remove_file(&png_path);
    assert!(renderer.remove_chunk_mesh(key));
}

#[test]
fn test_7_day_night_fog_wireframe_async_shot_and_gpu_info() {
    let size = [256, 192];
    let mut renderer = Renderer::offscreen(size).expect("创建 Metal 渲染器失败");

    // 验证 GpuInfo 映射。
    let info = renderer.report().to_gpu_info();
    assert_eq!(info.backend, "metal");
    assert!(!info.name.is_empty());
    assert!(info.limits.iter().any(|(k, _)| k == "metal_family"));

    renderer.set_fog(FogConfig {
        start: 10.0,
        end: 80.0,
        enabled: true,
    });
    renderer.set_wireframe(true);
    assert!(renderer.wireframe());

    let cubes = [Cube {
        center: [0.0, 0.0, -5.0],
        size: [2.0, 2.0, 2.0],
        color: 0xffffff,
        glow: 0.2,
    }];
    let frame = Frame {
        eye: DVec3::new(0.0, 0.0, 1.0),
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        seconds: 1.0,
        landscape: &cubes,
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 120.0,
    };

    let noon_path = temp_path("noon").with_extension("png");
    let night_path = temp_path("night").with_extension("png");

    renderer.set_time_of_day(0.5);
    renderer.request_screenshot(noon_path.clone());
    let (ctx, out) = make_hud(size, false);
    renderer
        .draw(&frame, &ctx, out, None)
        .expect("正午异步绘制失败");
    renderer.wait_idle();
    let outcomes = renderer.take_shot_outcomes();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].path, noon_path);
    assert!(outcomes[0].result.is_ok());

    renderer.set_time_of_day(0.0);
    renderer.set_wireframe(false);
    let (ctx2, out2) = make_hud(size, false);
    renderer
        .draw(&frame, &ctx2, out2, Some(&night_path))
        .expect("午夜绘制失败");

    let (_, _, noon_rgba) = read_png_rgba(&noon_path);
    let (_, _, night_rgba) = read_png_rgba(&night_path);
    let avg_luma = |buf: &[u8]| -> f32 {
        let sum: u64 = buf
            .chunks_exact(4)
            .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
            .sum();
        sum as f32 / (buf.len() as f32 / 4.0)
    };
    assert!(
        avg_luma(&noon_rgba) > avg_luma(&night_rgba) + 80.0,
        "正午天空应显著亮于午夜"
    );
    let _ = std::fs::remove_file(&noon_path);
    let _ = std::fs::remove_file(&night_path);
}
