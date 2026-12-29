//! 动态网格环形缓冲、阴影投射、手持光源、`RenderOrigin` 切换与 `±999 亿` 坐标离屏测试。

use glam::{DVec3, Vec3};
use mw_metal::{
    compile_wgsl_to_msl, validate_wgsl_on_metal, Coord, Renderer, ShadowConfig, ShadowQuality,
    TileSet, CHUNK_EDGE,
};
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

use crate::helpers::{make_hud, read_png_rgba, temp_path};

fn solid_tile(rgba: [u8; 4]) -> Vec<u8> {
    rgba.into_iter().cycle().take(4 * 4 * 4).collect()
}

fn horizontal_quad(key: [Coord; 3], x0: f32, x1: f32, y: f32, z0: f32, z1: f32) -> ChunkMesh {
    let mk = |x: f32, z: f32| ChunkVertex {
        pos: [x, y, z],
        normal: 2, // +Y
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
            vertices: vec![mk(x0, z0), mk(x1, z0), mk(x1, z1), mk(x0, z1)],
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    }
}

fn facing_quad(key: [Coord; 3], x_off: f32, y_off: f32, z: f32, size: f32) -> ChunkMesh {
    let mk = |x: f32, y: f32| ChunkVertex {
        pos: [x_off + x, y_off + y, z],
        normal: 4, // +Z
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
            vertices: vec![
                mk(-size, -size),
                mk(size, -size),
                mk(size, size),
                mk(-size, size),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    }
}

fn avg_rgb(rgba: &[u8]) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    let n = (rgba.len() / 4).max(1) as f64;
    for px in rgba.chunks_exact(4) {
        sum[0] += f64::from(px[0]);
        sum[1] += f64::from(px[1]);
        sum[2] += f64::from(px[2]);
    }
    [
        (sum[0] / n) as f32,
        (sum[1] / n) as f32,
        (sum[2] / n) as f32,
    ]
}

fn draw_rgba(renderer: &mut Renderer, frame: &Frame<'_>, size: [u32; 2], tag: &str) -> Vec<u8> {
    let path = temp_path(tag).with_extension("png");
    let (ctx, out) = make_hud(size, false);
    renderer
        .draw(frame, &ctx, out, Some(&path))
        .unwrap_or_else(|e| panic!("{tag} 绘制失败: {e}"));
    let (_, _, rgba) = read_png_rgba(&path);
    let _ = std::fs::remove_file(&path);
    rgba
}

#[test]
fn test_12_attached_wgsl_compiles_with_naga_and_metal() {
    let src = include_str!("../../src/shaders/attached.wgsl");
    let msl = compile_wgsl_to_msl(src).expect("naga 编译 attached.wgsl 失败");
    for entry in [
        "vs_space",
        "vs_dynamic",
        "vs_part",
        "fs_attached_opaque",
        "fs_attached_translucent",
    ] {
        assert!(msl.msl_name(entry).is_some(), "缺少入口点 {entry}");
    }
    validate_wgsl_on_metal(src).expect("实机编译 attached.wgsl MTLLibrary 失败");
}

#[test]
fn test_13_dynamic_mesh_casts_shadow_and_responds_to_hand_lamp() {
    let size = [256, 192];
    let mut r = Renderer::offscreen(size).expect("offscreen");
    r.set_time_of_day(0.42);
    r.set_clouds_enabled(false);
    r.set_tiles(&TileSet::new(4, vec![solid_tile([240, 240, 240, 255])]))
        .expect("tiles");

    let ground = [Cube {
        center: [0.0, -2.0, -6.0],
        size: [20.0, 1.0, 20.0],
        color: 0xe8e8e8,
        glow: 0.0,
    }];
    let frame = Frame {
        eye: DVec3::new(0.0, 5.5, 4.5),
        forward: Vec3::new(0.0, -0.55, -0.83).normalize(),
        up: Vec3::Y,
        seconds: 1.0,
        landscape: &ground,
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 120.0,
    };

    r.set_dynamic_meshes(&[horizontal_quad([0, 0, 0], -3.0, 3.0, 2.5, -8.5, -3.5)]);
    assert_eq!(r.dynamic_mesh_count(), 1);
    r.set_shadow_config(ShadowConfig {
        quality: ShadowQuality::Medium,
        bias: 0.002,
        strength: 0.78,
    });
    let on_rgb = avg_rgb(&draw_rgba(&mut r, &frame, size, "dyn-shadow-on"));

    r.set_shadow_quality(ShadowQuality::Off);
    let off_rgb = avg_rgb(&draw_rgba(&mut r, &frame, size, "dyn-shadow-off"));
    assert!(
        off_rgb[0] > on_rgb[0] + 1.5,
        "动态网格应投射方向光阴影 (off={off_rgb:?}, on={on_rgb:?})"
    );

    // 夜间环境下开启手持光源应显著提亮动态网格像素。
    r.set_time_of_day(0.0);
    r.set_dynamic_meshes(&[facing_quad([0, 0, 0], 0.0, 0.0, -4.0, 2.0)]);
    let night_frame = Frame {
        eye: DVec3::new(0.0, 0.0, 0.0),
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        seconds: 2.0,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 120.0,
    };
    r.set_hand_lamp([0.0, 0.0, -2.5], 0.0);
    let dark_rgb = avg_rgb(&draw_rgba(&mut r, &night_frame, size, "dyn-lamp-off"));
    r.set_hand_lamp([0.0, 0.0, -2.5], 1.0);
    let lit_rgb = avg_rgb(&draw_rgba(&mut r, &night_frame, size, "dyn-lamp-on"));
    assert!(
        lit_rgb[0] > dark_rgb[0] + 5.0,
        "手持光源应提亮动态网格 (dark={dark_rgb:?}, lit={lit_rgb:?})"
    );
}

#[test]
fn test_14_origin_switch_has_zero_lag_and_hundred_billion_coords_render() {
    let size = [160, 120];
    let mut r = Renderer::offscreen(size).expect("offscreen");
    r.set_time_of_day(0.5);
    r.set_clouds_enabled(false);
    r.set_shadow_quality(ShadowQuality::Off);
    r.set_tiles(&TileSet::new(4, vec![solid_tile([245, 45, 45, 255])]))
        .expect("tiles");

    // 1) 在原点 [0, 0] 绘制正前方的红色动态方块，记录红色像素数。
    let base_frame = Frame {
        eye: DVec3::new(0.0, 0.0, 4.0),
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
    r.set_dynamic_meshes(&[facing_quad([0, 0, 0], 0.0, 0.0, 0.0, 1.5)]);
    let px0 = draw_rgba(&mut r, &base_frame, size, "dyn-origin-0");
    let count_red = |buf: &[u8]| -> usize {
        buf.chunks_exact(4)
            .filter(|p| p[0] > p[1].saturating_add(40) && p[0] > p[2].saturating_add(40))
            .count()
    };
    let red0 = count_red(&px0);
    assert!(red0 > 1500, "基准动态红块应可见 (red={red0})");

    // 2) 瞬间跳转到 ±999 亿格并同时提交新动态网格：首帧即触发 RenderOrigin 切换，不得滞后 1 帧。
    for target in [99_900_000_000_i64, -99_900_000_000_i64] {
        let key = [
            target.div_euclid(CHUNK_EDGE),
            0,
            (-target).div_euclid(CHUNK_EDGE),
        ];
        let base_x = (key[0] * CHUNK_EDGE) as f64;
        let base_z = (key[2] * CHUNK_EDGE) as f64;
        let far_frame = Frame {
            eye: DVec3::new(base_x, 0.0, base_z + 4.0),
            forward: Vec3::NEG_Z,
            up: Vec3::Y,
            seconds: 2.0,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 65.0,
            far: 120.0,
        };
        r.set_dynamic_meshes(&[facing_quad(key, 0.0, 0.0, 0.0, 1.5)]);
        let px_far = draw_rgba(&mut r, &far_frame, size, "dyn-origin-far");
        let red_far = count_red(&px_far);
        assert!(
            red_far.abs_diff(red0) < red0 / 10,
            "target={target} 原点切换首帧动态红块应零偏移 (base={red0}, far={red_far})"
        );
    }
}
