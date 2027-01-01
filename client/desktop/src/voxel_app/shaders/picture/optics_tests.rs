//! 光学镜头预设经无头菜单（键盘/鼠标）同步至渲染器，并核对五档默认关闭且零额外通道。

use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_ui::settings::ShaderTier;

#[test]
fn five_baseline_tiers_keep_optical_warp_disabled() {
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
        assert!(!mapped.optical.enabled);
        assert!(!mapped.optical.warp_active());
    }
}

#[test]
fn headless_menu_syncs_optical_lens_to_renderer() {
    let start = Settings::default();
    let mut chosen = super::cinema_tests::step_first(&start, 1, "optics");
    chosen.optics.preset_id = 13;
    chosen.optics.fisheye_crop = FisheyeCrop::MatchWidth;
    chosen.optics.recon = WarpRecon::TaaJitter;
    assert!(chosen.optics.enabled);

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("基础档");
    assert_eq!(sync(&mut gpu, &chosen, false), Ok(false));
    let applied = gpu.lens_settings().optical;
    assert!(applied.enabled);
    assert!(applied.warp_active());
    assert_eq!(applied.preset_id, 13);
    assert_eq!(
        applied.fisheye_crop,
        optics::lenses::FisheyeCrop::MatchWidth
    );
    assert_eq!(applied.recon, optics::lenses::WarpRecon::TaaJitter);

    chosen.optics.enabled = false;
    sync(&mut gpu, &chosen, false).unwrap();
    assert!(!gpu.lens_settings().optical.warp_active());
}
