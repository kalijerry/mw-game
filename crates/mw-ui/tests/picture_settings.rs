//! 画质设置：旧配置照原样、单项覆盖、按包保存、镜头和防晕。

use mw_ui::settings::picture::sample::SAMPLE_PACKS;
use mw_ui::settings::picture::{
    DepthMode, LensStyle, QualityItem as Item, QualityLevel as Level, BUILTIN_PACK,
};
use mw_ui::settings::{Settings, ShaderTier};

fn reload(s: &Settings) -> Settings {
    Settings::from_json(&s.to_json()).unwrap()
}

#[test]
fn old_files_keep_their_picture() {
    for (name, tier) in [
        ("basic", ShaderTier::Basic),
        ("low", ShaderTier::Low),
        ("medium", ShaderTier::Medium),
        ("high", ShaderTier::High),
        ("top", ShaderTier::Top),
    ] {
        let s = Settings::from_json(&format!(
            r#"{{"shaders":"{name}","glow":true,"depth_blur":true,"particles":"reduced"}}"#
        ))
        .unwrap();
        assert_eq!((s.shaders, s.shader_pack.as_str()), (tier, BUILTIN_PACK));
        assert!(s.custom_items().is_empty());
        let lens = s.shown_lens();
        assert_eq!(lens.glow_strength, 1.0);
        assert_eq!(lens.depth_of_field, DepthMode::Background);
        assert_eq!(reload(&s), s);
    }
    let s = Settings::from_json("{}").unwrap();
    assert_eq!(s, Settings::default());
    assert_eq!(s.lens_style(), LensStyle::Clear);
}

#[test]
fn one_item_makes_custom_and_leaves_the_rest() {
    let mut s = Settings::default();
    s.select_preset(ShaderTier::High);
    let before = s.picture_snapshot();
    s.set_quality(Item::Shadows, Level::Low);
    assert_eq!(s.custom_items(), [Item::Shadows]);
    assert_eq!(s.quality_level(Item::VoxelReflection), Level::High);
    s.set_quality(Item::IndirectLight, Level::Off);
    assert!(!s.global_light);
    assert_eq!(s.quality_level(Item::LampShadows), Level::High);
    assert_eq!(reload(&s), s);
    s.reset_quality(&[Item::Shadows]);
    assert_eq!(s.custom_items(), [Item::IndirectLight]);
    s.restore_picture(&before);
    assert_eq!(s.picture_snapshot(), before);
    s.set_quality(Item::Water, Level::Off);
    s.set_quality(Item::Water, Level::High);
    assert!(s.quality.is_empty(), "改回预设值就恢复标签");
    s.set_quality(Item::Water, Level::Off);
    s.select_preset(ShaderTier::Medium);
    assert!(s.custom_items().is_empty());
}

#[test]
fn lower_tiers_can_turn_indirect_light_on() {
    let mut s = Settings::default();
    s.select_preset(ShaderTier::Low);
    assert_eq!(s.quality_level(Item::IndirectLight), Level::Off);
    s.set_quality(Item::IndirectLight, Level::High);
    assert_eq!(reload(&s).quality_level(Item::IndirectLight), Level::High);
}

#[test]
fn each_pack_remembers_its_own_choice_even_when_missing() {
    let mut s = Settings::default();
    s.select_preset(ShaderTier::Top);
    s.set_quality(Item::Shadows, Level::Low);
    // 同名不同标识、同名字不同来源、找不到的包，各记各的。
    for (pack, tier) in SAMPLE_PACKS[1..].iter().zip([
        ShaderTier::Low,
        ShaderTier::High,
        ShaderTier::Medium,
        ShaderTier::Basic,
    ]) {
        s.select_pack(pack.key);
        assert!(s.quality.is_empty());
        s.select_preset(tier);
    }
    let mut s = reload(&s);
    assert_eq!(s.shader_pack, "local:gone", "缺包也保留选择");
    s.select_pack("local:shore-a");
    assert_eq!(s.shaders, ShaderTier::Low);
    s.select_pack("local:shore-b");
    assert_eq!(s.shaders, ShaderTier::High);
    s.select_pack(BUILTIN_PACK);
    assert_eq!(s.shaders, ShaderTier::Top);
    assert_eq!(s.quality_level(Item::Shadows), Level::Low);
}

#[test]
fn lens_is_separate_and_comfort_only_hides() {
    let mut s = Settings::default();
    s.select_preset(ShaderTier::High);
    s.set_lens_style(LensStyle::Cinematic);
    assert_eq!(s.lens_style(), LensStyle::Cinematic);
    assert!(s.custom_items().is_empty());
    s.set_depth_mode(DepthMode::Photo);
    assert_eq!(s.lens_style(), LensStyle::Custom);
    s.accessibility.comfort = true;
    let shown = s.shown_lens();
    assert_eq!(shown.depth_of_field, DepthMode::Off);
    assert_eq!(shown.prefs.flare, 0.0);
    s.accessibility.comfort = false;
    assert_eq!(reload(&s).shown_lens().depth_of_field, DepthMode::Photo);
    s.set_glow_strength(0.0);
    assert!(!s.glow);
    s.set_lens_style(LensStyle::Clear);
    assert_eq!(s.lens_style(), LensStyle::Clear);
}

#[test]
fn a_bad_value_only_loses_itself() {
    let s = Settings::from_json(
        r#"{"fov":90,"vsync":"maybe","shaders":"high","future":1,
            "quality":{"shadows":"low","water":"ultra","gone_item":"off"},
            "lens":{"vignette":0.5,"depth_of_field":"later","flare":9},
            "parked_packs":{"local:x":{"preset":"later","quality":7}}}"#,
    )
    .unwrap();
    assert_eq!((s.fov, s.shaders, s.vsync), (90.0, ShaderTier::High, true));
    assert_eq!(s.custom_items(), [Item::Shadows]);
    assert_eq!((s.lens.vignette, s.lens.flare), (0.5, 1.0));
    assert_eq!(s.lens.depth_of_field, DepthMode::Background);
    assert!(s.parked_packs.contains_key("local:x"));
    assert!(Settings::from_json("[1]").is_err());
    assert!(Settings::from_json("{").is_err());
}
