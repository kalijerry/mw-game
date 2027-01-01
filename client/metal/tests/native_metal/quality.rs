//! 实机验证光影档位（`Tier`）、MetalFX 超分回退与帧生成（`framegen`）生命周期。

use glam::Vec3;
use mw_metal::{GenerationMode, GenerationState, Renderer, SubmergedState, Tier, UpscaleMode};

use super::helpers::{make_frame, make_hud, read_png_rgba, sample_cubes, temp_path};

#[test]
fn test_tier_switching_and_layered_flag() {
    let mut renderer = Renderer::offscreen([128, 128]).expect("打开 Metal 后端失败");
    assert_eq!(renderer.tier(), Tier::Baseline);
    assert!(!renderer.is_layered());

    for tier in [Tier::Low, Tier::Medium, Tier::High, Tier::Top] {
        renderer.set_tier(tier).expect("切换档位失败");
        assert_eq!(renderer.tier(), tier);
        assert!(renderer.is_layered());
    }

    renderer.set_tier(Tier::Baseline).expect("退回基础档失败");
    assert_eq!(renderer.tier(), Tier::Baseline);
    assert!(!renderer.is_layered());
}

#[test]
fn test_metalfx_upscale_and_framegen_lifecycle() {
    let mut renderer = Renderer::offscreen([320, 180]).expect("打开 Metal 后端失败");
    let report = renderer.report().clone();
    let cubes = sample_cubes();

    renderer.set_upscale(0.67, UpscaleMode::MetalFxTemporal);
    assert_eq!(renderer.upscale_mode(), UpscaleMode::MetalFxTemporal);
    if report.metalfx_temporal {
        assert_eq!(renderer.upscale_active_mode(), UpscaleMode::MetalFxTemporal);
        assert_eq!(renderer.upscale_refused(), None);
    }

    // 超出时域超分通常支持的倍率区间时应给出可见回退说明或保持稳定。
    renderer.set_upscale(0.25, UpscaleMode::MetalFxTemporal);
    if renderer.upscale_active_mode() != UpscaleMode::MetalFxTemporal {
        assert!(
            renderer.upscale_refused().is_some(),
            "发生回退时 upscale_refused 应包含可读原因"
        );
    }

    // 切回有效倍率并关闭超分时清空拒绝原因。
    renderer.set_upscale(1.0, UpscaleMode::Off);
    assert_eq!(renderer.upscale_active_mode(), UpscaleMode::Off);
    assert_eq!(renderer.upscale_refused(), None);

    if !report.metalfx_frame_interpolation {
        assert!(renderer.set_frame_interpolation(true).is_err());
        assert!(renderer.frame_generation_problem().is_some());
        renderer.remove_frame_generator();
        assert!(renderer.frame_generation_problem().is_none());
        return;
    }

    renderer.set_upscale(0.67, UpscaleMode::MetalFxTemporal);
    renderer
        .set_frame_interpolation(true)
        .expect("开启原生 MetalFX 插帧失败");
    renderer.set_generation_limit(Some(60));
    renderer.set_generation_mode(GenerationMode::Always);
    assert_eq!(renderer.generation_state(), Some(GenerationState::Starting));

    let draw = |renderer: &mut Renderer, i: u32| {
        let eye = Vec3::new(i as f32 * 0.25, 2.5, 9.0);
        let frame = make_frame(eye, i as f32 * 0.016, &cubes);
        let (ctx, out) = make_hud([320, 180], true);
        renderer
            .draw(&frame, &ctx, out, None)
            .expect("插帧渲染失败")
    };
    for i in 0..3 {
        draw(&mut renderer, i);
    }
    renderer.wait_idle();

    let counts = renderer.presented().expect("应上报帧计数");
    assert_eq!(counts.real, 3);
    assert!(counts.generated >= 1, "应至少生成 1 帧插帧画面");
    assert_eq!(renderer.generation_state(), Some(GenerationState::Running));
    assert!(renderer.presented_gaps().is_some());

    renderer.set_generation_mode(GenerationMode::Paused);
    assert_eq!(renderer.generation_state(), Some(GenerationState::Paused));
    assert!(!draw(&mut renderer, 3).frame_interpolated);
    renderer.set_generation_mode(GenerationMode::Always);
    assert!(draw(&mut renderer, 4).frame_interpolated);

    renderer
        .set_frame_interpolation(false)
        .expect("关闭插帧失败");
    assert!(!renderer.frame_interpolation());
    assert_eq!(renderer.generation_state(), None);
    assert_eq!(renderer.presented(), None);
    assert_eq!(renderer.presented_gaps(), None);
    assert_eq!(renderer.frame_generation_problem(), None);
    assert!(!draw(&mut renderer, 5).frame_interpolated);
    renderer
        .set_frame_interpolation(true)
        .expect("重新开启插帧失败");
    assert!(!draw(&mut renderer, 6).frame_interpolated);
    assert!(draw(&mut renderer, 7).frame_interpolated);
}

#[test]
fn submerged_color_reaches_the_active_scaler_or_fallback() {
    let size = [320, 240];
    let mut renderer = Renderer::offscreen(size).expect("打开 Metal 后端失败");
    let report = renderer.report();
    let spatial = if report.metalfx_spatial {
        UpscaleMode::MetalFxSpatial
    } else {
        UpscaleMode::Off
    };
    let temporal = if report.metalfx_temporal {
        UpscaleMode::MetalFxTemporal
    } else {
        spatial
    };
    renderer.set_submerged(SubmergedState {
        in_lava: true,
        ..Default::default()
    });
    let cubes = sample_cubes();
    let frame = make_frame(Vec3::new(0.0, 0.0, 1.0), 1.5, &cubes);

    for (requested, expected, tag) in [
        (UpscaleMode::MetalFxSpatial, spatial, "lava-spatial"),
        (UpscaleMode::MetalFxTemporal, temporal, "lava-temporal"),
    ] {
        renderer.set_upscale(0.67, requested);
        let (ctx, out) = make_hud(size, false);
        let path = temp_path(tag).with_extension("png");
        let stats = renderer
            .draw(&frame, &ctx, out, Some(&path))
            .expect("浸没帧绘制失败");
        let (width, height, rgba) = read_png_rgba(&path);
        let _ = std::fs::remove_file(&path);

        assert_eq!(stats.render_size, [214, 161]);
        assert_eq!([width, height], size);
        assert_eq!(
            stats.upscale_mode,
            expected,
            "{:?}",
            renderer.upscale_refused()
        );
        assert_eq!(stats.upscaled, expected != UpscaleMode::Off);
        assert_eq!(renderer.upscale_refused().is_some(), expected != requested);
        let lava_pixels = rgba
            .chunks_exact(4)
            .filter(|px| px[0] > px[2].saturating_add(40))
            .count();
        assert!(lava_pixels > rgba.len() / 8, "{expected:?} 应保留熔岩色调");
    }
}
