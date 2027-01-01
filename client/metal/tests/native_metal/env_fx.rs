//! D1 环境特效实机 Metal 集成测试：方向光阴影、天气云雨雪、水体表面与水下/熔岩浸没后处理。
use glam::{DVec3, Vec3};
use mw_metal::{
    validate_wgsl_on_metal, Renderer, ShadowConfig, ShadowQuality, SubmergedState, TileSet,
    UpscaleMode, WeatherState,
};
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::sky::{DayCycle, SkyState};
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

use crate::helpers::{make_hud, read_png_rgba, temp_path};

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

fn solid_tile(rgba: [u8; 4], size: u32) -> Vec<u8> {
    rgba.into_iter()
        .cycle()
        .take((size * size * 4) as usize)
        .collect()
}

fn draw_and_avg(renderer: &mut Renderer, frame: &Frame<'_>, size: [u32; 2], tag: &str) -> [f32; 3] {
    let path = temp_path(tag).with_extension("png");
    let (ctx, out) = make_hud(size, false);
    renderer
        .draw(frame, &ctx, out, Some(&path))
        .unwrap_or_else(|e| panic!("{tag} 绘制失败: {e}"));
    let (_, _, rgba) = read_png_rgba(&path);
    let _ = std::fs::remove_file(&path);
    avg_rgb(&rgba)
}

fn scene_uniforms_block(wgsl: &str) -> &str {
    let start = wgsl
        .find("struct SceneUniforms {")
        .expect("缺少 struct SceneUniforms");
    let end = start + wgsl[start..].find('}').expect("SceneUniforms 未闭合") + 1;
    &wgsl[start..end]
}

#[test]
fn test_8_env_shaders_compile_on_live_metal() {
    let scene_src = include_str!("../../src/shaders/scene.wgsl");
    let expected_uniform = scene_uniforms_block(scene_src);
    for (name, src) in [
        ("shadow.wgsl", include_str!("../../src/shaders/shadow.wgsl")),
        (
            "weather.wgsl",
            include_str!("../../src/shaders/weather.wgsl"),
        ),
        (
            "water_post.wgsl",
            include_str!("../../src/shaders/water_post.wgsl"),
        ),
        ("scene.wgsl", scene_src),
        ("voxel.wgsl", include_str!("../../src/shaders/voxel.wgsl")),
        (
            "world_voxel.wgsl",
            include_str!("../../src/shaders/world_voxel.wgsl"),
        ),
        (
            "armor_overlay.wgsl",
            include_str!("../../src/shaders/armor_overlay.wgsl"),
        ),
        (
            "attached.wgsl",
            include_str!("../../src/shaders/attached.wgsl"),
        ),
        ("breach.wgsl", include_str!("../../src/shaders/breach.wgsl")),
        ("crack.wgsl", include_str!("../../src/shaders/crack.wgsl")),
        (
            "monitors.wgsl",
            include_str!("../../src/shaders/monitors.wgsl"),
        ),
        (
            "particles_fx.wgsl",
            include_str!("../../src/shaders/particles_fx.wgsl"),
        ),
    ] {
        if src.contains("struct SceneUniforms {") {
            assert_eq!(
                scene_uniforms_block(src),
                expected_uniform,
                "{name} 的 SceneUniforms 布局与 scene.wgsl 不一致"
            );
        }
        validate_wgsl_on_metal(src).unwrap_or_else(|e| panic!("实机编译 {name} 失败: {e}"));
    }
}

#[test]
fn test_9_shadow_map_toggle_and_occlusion_effect() {
    let size = [256, 192];
    let mut renderer = Renderer::offscreen(size).expect("创建 Metal 渲染器失败");
    renderer.set_time_of_day(0.42);
    renderer.set_clouds_enabled(false);
    let cubes = [
        Cube {
            center: [0.0, -2.0, -6.0],
            size: [20.0, 1.0, 20.0],
            color: 0xe8e8e8,
            glow: 0.0,
        },
        Cube {
            center: [0.0, 2.0, -6.0],
            size: [4.5, 1.5, 4.5],
            color: 0xffffff,
            glow: 0.0,
        },
    ];
    let frame = Frame {
        eye: DVec3::new(0.0, 5.5, 4.5),
        forward: Vec3::new(0.0, -0.55, -0.83).normalize(),
        up: Vec3::Y,
        seconds: 1.0,
        landscape: &cubes,
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 120.0,
    };

    renderer.set_shadow_config(ShadowConfig {
        quality: ShadowQuality::Medium,
        bias: 0.002,
        strength: 0.72,
    });
    let on_rgb = draw_and_avg(&mut renderer, &frame, size, "shadow-on");
    let redraws = renderer.shadow_stats().redraws;
    assert_eq!((redraws, renderer.shadow_stats().map_size), (1, 1024));

    renderer.set_shadow_quality(ShadowQuality::Off);
    assert_eq!(renderer.shadow_stats().map_size, 0);
    let off_rgb = draw_and_avg(&mut renderer, &frame, size, "shadow-off");
    assert_eq!(renderer.shadow_stats().redraws, redraws);
    assert!(
        off_rgb[0] > on_rgb[0] + 1.5,
        "关闭阴影后画面应亮于开启阴影 (off={off_rgb:?}, on={on_rgb:?})"
    );
}

#[test]
fn test_10_weather_clouds_rain_and_snow_render() {
    let size = [256, 192];
    let mut renderer = Renderer::offscreen(size).expect("创建 Metal 渲染器失败");
    renderer.set_time_of_day(0.5);
    renderer.set_shadow_quality(ShadowQuality::Off);
    let frame = Frame {
        eye: DVec3::new(0.0, 2.0, 0.0),
        forward: Vec3::new(0.0, 0.45, -0.89).normalize(),
        up: Vec3::Y,
        seconds: 2.5,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.0,
        far: 120.0,
    };

    renderer.set_clouds_enabled(false);
    let clear_rgb = draw_and_avg(&mut renderer, &frame, size, "weather-clear");

    renderer.set_clouds_enabled(true);
    let mut storm_sky: SkyState = DayCycle::new(0.5).state();
    storm_sky.overcast = 0.85;
    storm_sky.storm = 0.6;
    storm_sky.zenith = [0.22, 0.26, 0.32];
    storm_sky.horizon = [0.36, 0.40, 0.46];
    storm_sky.fog = [0.32, 0.36, 0.42];
    renderer.set_sky_override(Some(storm_sky));
    renderer.set_weather(WeatherState {
        gloom: 0.7,
        rain: 0.9,
        storm: 0.6,
        wet: 0.8,
        overcast: 0.85,
        cloud_clock: 14.0,
        ..Default::default()
    });
    let rain_rgb = draw_and_avg(&mut renderer, &frame, size, "weather-rain");

    renderer.set_weather(WeatherState {
        rain: 0.85,
        overcast: 0.75,
        cloud_clock: 18.0,
        force_snow: true,
        ..Default::default()
    });
    let _ = draw_and_avg(&mut renderer, &frame, size, "weather-snow");
    assert!(
        (clear_rgb[2] - rain_rgb[2]).abs() > 15.0,
        "暴雨云层天空应与晴空有显著色差 (clear={clear_rgb:?}, rain={rain_rgb:?})"
    );
}

#[test]
fn test_11_water_surface_underwater_and_lava_post_fx() {
    let size = [256, 192];
    let mut renderer = Renderer::offscreen(size).expect("创建 Metal 渲染器失败");
    renderer.set_time_of_day(0.5);
    renderer.set_clouds_enabled(false);
    renderer.set_shadow_quality(ShadowQuality::Off);
    let tiles = TileSet::new(4, vec![solid_tile([60, 140, 220, 190], 4)]);
    renderer.set_tiles(&tiles).expect("上传水贴图失败");
    let mk = |x: f32, z: f32, u: u8, v: u8| ChunkVertex {
        pos: [x, 0.0, z],
        normal: 2,
        u,
        v,
        tile: 0,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 2,
    };
    let water_mesh = ChunkMesh {
        key: [0, 0, 0],
        revision: 1,
        opaque: MeshPart::default(),
        translucent: MeshPart {
            vertices: vec![
                mk(-8.0, -12.0, 0, 0),
                mk(8.0, -12.0, 1, 0),
                mk(8.0, 4.0, 1, 1),
                mk(-8.0, 4.0, 0, 1),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        lamps: vec![],
    };
    assert!(renderer.upload_chunk_mesh(&water_mesh));
    let cubes = [Cube {
        center: [0.0, 1.0, -6.0],
        size: [3.0, 3.0, 3.0],
        color: 0xffffff,
        glow: 0.2,
    }];
    let frame = Frame {
        eye: DVec3::new(0.0, 3.0, 3.0),
        forward: Vec3::new(0.0, -0.35, -0.93).normalize(),
        up: Vec3::Y,
        seconds: 1.5,
        landscape: &cubes,
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.0,
        far: 120.0,
    };

    let dry_rgb = draw_and_avg(&mut renderer, &frame, size, "fx-dry");
    renderer.set_submerged(SubmergedState {
        surface_y: 6.0,
        sky: 0.9,
        lamp: 0.1,
        underwater: true,
        in_lava: false,
    });
    let water_rgb = draw_and_avg(&mut renderer, &frame, size, "fx-underwater");
    renderer.set_submerged(SubmergedState {
        surface_y: 6.0,
        sky: 0.0,
        lamp: 1.0,
        underwater: false,
        in_lava: true,
    });
    let lava_rgb = draw_and_avg(&mut renderer, &frame, size, "fx-lava");
    assert!(
        water_rgb[2] > water_rgb[0] + 15.0 && water_rgb[0] < dry_rgb[0],
        "水下后处理应吸收红光并偏蓝青 (dry={dry_rgb:?}, water={water_rgb:?})"
    );
    assert!(
        lava_rgb[0] > lava_rgb[2] + 40.0 && lava_rgb[0] > lava_rgb[1] + 20.0,
        "熔岩浸没应呈强烈橙红色 (lava={lava_rgb:?})"
    );

    for mode in [UpscaleMode::MetalFxSpatial, UpscaleMode::MetalFxTemporal] {
        renderer.set_upscale(0.67, mode);
        assert_eq!(renderer.render_size(), [172, 129]);
        let rgb = draw_and_avg(&mut renderer, &frame, size, "fx-lava-upscaled");
        assert!(rgb[0] > rgb[2] + 40.0, "{mode:?} 应保留熔岩色调 ({rgb:?})");
    }
}
