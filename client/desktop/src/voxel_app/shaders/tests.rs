use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};

#[test]
fn fast_raster_overrides_saved_tiers_and_uses_native_resolution() {
    for setting in ShaderTier::ALL {
        assert_eq!(startup_tier(Tier::Baseline, setting, true), Tier::Baseline);
        assert_eq!(startup_tier(Tier::Baseline, setting, false), tier(setting));
    }
    assert_eq!(startup_tier(Tier::High, ShaderTier::Low, false), Tier::High);
    let q = host::FAST_RASTER;
    assert_eq!(q.scale, 1.);
    assert!(!q.temporal && !q.glow && !q.depth_blur);
}

#[test]
fn the_layered_tiers_fall_back_to_the_lowest_without_room() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    let on = |gpu: &mut Renderer| gpu.voxels().map(|(v, _)| v.tier());
    let full = |_: &Renderer, _: Tier| Err("装不下".to_owned());
    assert_eq!(settle(&mut gpu, ShaderTier::Top, full), ShaderTier::Basic);
    assert_eq!(on(&mut gpu), Some(Tier::Baseline));
    let got = settle(&mut gpu, ShaderTier::Top, Renderer::room_for_layered);
    assert_eq!((got, on(&mut gpu)), (ShaderTier::Top, Some(Tier::Top)));
}

#[test]
fn a_failed_tier_steps_down_one_at_a_time() {
    use ShaderTier::{Basic, High, Low, Medium, Top};
    assert_eq!(steps(Top), [Top, High, Medium, Low, Basic]);
    assert_eq!(steps(High), [High, Medium, Low, Basic]);
    assert_eq!(steps(Low), [Low, Basic]);
}

#[test]
fn ai_is_explicit_and_uses_half_resolution() {
    let settings = Settings::from_json(r#"{"upscale":{"method":"ai","scale":80}}"#).unwrap();
    assert_eq!(method(&settings), UpscaleMethod::Ai);
    assert!(settings.upscale.temporal());
    assert_eq!(settings.upscale.scale(), 50);
    assert_eq!(settings.upscale.sharpness(), 0.);
}

#[test]
fn neural_defaults_to_v2_and_locks_half_resolution() {
    let settings = Settings::from_json(r#"{"upscale":{"method":"neural","scale":80}}"#).unwrap();
    assert_eq!(method(&settings), UpscaleMethod::General);
    assert_eq!(settings.upscale.neural_model, settings::NeuralModel::V2);
    assert!(settings.upscale.temporal());
    assert_eq!(settings.upscale.scale(), 50);
    assert_eq!(settings.upscale.sharpness(), 0.);
}

fn state(setting: ShaderTier, forced: bool, settled: Option<ShaderTier>) -> Shaders {
    Shaders {
        setting,
        forced,
        settled,
        roomy: 0,
        warned: false,
        neural_warned: false,
        installed_neural: None,
        refusal_shown: None,
        unavailable: false,
        auto: Default::default(),
    }
}

#[test]
fn failed_in_game_switch_updates_settings_and_requests_persist() {
    let mut shaders = state(ShaderTier::High, false, None);
    let mut settings = Settings {
        shaders: ShaderTier::Top,
        ..Default::default()
    };
    let (fallback, persist) = shaders.sync_tier(&mut settings, |_| ShaderTier::High);
    assert_eq!((fallback, persist), (Some(ShaderTier::High), true));
    assert_eq!(settings.shaders, ShaderTier::High);
    assert_eq!(shaders.setting, ShaderTier::High);
    let roundtrip = Settings::from_json(&settings.to_json()).unwrap();
    assert_eq!(roundtrip.shaders, ShaderTier::High);
}

#[test]
fn failed_startup_saved_tier_writes_back_fallback() {
    let mut shaders = state(ShaderTier::Top, false, Some(ShaderTier::High));
    let mut settings = Settings {
        shaders: ShaderTier::Top,
        ..Default::default()
    };
    let (fallback, persist) = shaders.sync_tier(&mut settings, |_| unreachable!());
    assert_eq!((fallback, persist), (Some(ShaderTier::High), true));
    assert_eq!(settings.shaders, ShaderTier::High);
    assert_eq!(shaders.setting, ShaderTier::High);
}

#[test]
fn failed_cli_forced_tier_keeps_saved_setting_untouched() {
    let mut shaders = state(ShaderTier::Basic, true, Some(ShaderTier::High));
    let mut settings = Settings {
        shaders: ShaderTier::Basic,
        ..Default::default()
    };
    let (fallback, persist) = shaders.sync_tier(&mut settings, |_| unreachable!());
    assert_eq!((fallback, persist), (Some(ShaderTier::High), false));
    assert_eq!(settings.shaders, ShaderTier::Basic);
    assert_eq!(shaders.setting, ShaderTier::Basic);
}
