//! 物理相机设置经无头菜单（键盘/鼠标）同步到离屏渲染器，并核对五档默认中性与 C-PL 参数生效。

use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_ui::settings::ShaderTier;

#[test]
fn five_baseline_tiers_keep_camera_neutral() {
    for tier in [
        ShaderTier::Basic,
        ShaderTier::Low,
        ShaderTier::Medium,
        ShaderTier::High,
        ShaderTier::Top,
    ] {
        let mut s = Settings::default();
        s.select_preset(tier);
        let mapped = lens_settings(
            &s.shown_lens(),
            &s.camera,
            &s.shown_optics(),
            &s.look,
            tier != ShaderTier::Basic,
        );
        assert!(mapped.basic.camera.is_neutral());
        assert_eq!(mapped.basic.camera.cpl_uniform(), 0.0);
    }
}

#[test]
fn headless_menu_updates_camera_and_cpl_on_renderer() {
    let start = Settings::default();
    let mut chosen = super::cinema_tests::step_first(&start, 1, "camera");
    assert_eq!(chosen.camera.exposure_mode, ExposureMode::Manual);
    chosen.camera.meter_mode = MeterMode::Spot;
    chosen.camera.histogram_metering = true;
    chosen.camera.nd_stops = 3;
    chosen.camera.cpl_enabled = true;
    chosen.camera.cpl_angle_deg = 90.0;

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("基础档");
    assert_eq!(sync(&mut gpu, &chosen, false), Ok(false));
    let applied = gpu.lens_settings().basic.camera;
    assert_eq!(applied.mode, camera_opt::ExposureMode::Manual);
    assert_eq!(applied.meter, camera_opt::MeterMode::Spot);
    assert!(applied.histogram);
    assert_eq!(applied.nd_stops, 3);
    assert!(applied.cpl_enabled);
    assert!((applied.cpl_uniform() - 2.0).abs() < 1e-4);

    // 验证轻量画法与分层/影视画法均能编过 cpl_reflect 着色器。
    for tier in [Tier::Low, Tier::Cinema] {
        crate::voxel_view::set_shaders(&mut gpu, tier).expect("着色器编译应成功");
        let (v, _) = gpu.voxels().expect("体素渲染器");
        assert_eq!(v.tier(), tier, "编译失败会退档");
    }

    // 验证 0° 与关闭时衰减倍率不同。
    chosen.camera.cpl_angle_deg = 0.0;
    sync(&mut gpu, &chosen, false).unwrap();
    assert!((gpu.lens_settings().basic.camera.cpl_uniform() - 1.0).abs() < 1e-4);
    chosen.camera.cpl_enabled = false;
    sync(&mut gpu, &chosen, false).unwrap();
    assert_eq!(gpu.lens_settings().basic.camera.cpl_uniform(), 0.0);
}
