//! 渲染比例、超分和插帧选项的取值与存盘。

use super::super::Settings;
use super::*;

#[test]
fn sliders_round_trip_and_files_are_clamped() {
    let mut s = Settings::default();
    for scale in (SCALE.0..=SCALE.1).step_by(usize::from(SCALE.2)) {
        s.upscale.scale = Some(scale);
        let t = s.fraction(Field::RenderScale);
        s.upscale.scale = Some(50);
        s.set_fraction(Field::RenderScale, t);
        assert_eq!(s.upscale.scale, Some(scale));
    }
    let s = Settings::from_json(r#"{"upscale": {"scale": 7, "sharpness": 9}}"#).unwrap();
    assert_eq!((s.upscale.scale, s.upscale.sharpness), (Some(35), 1.0));
    assert_eq!(s.upscale.temporal, None);
}

#[test]
fn upscaling_is_a_switch() {
    let mut s = Settings::default();
    assert!(Settings::is_toggle(Field::Upscale));
    s.toggle(Field::Upscale);
    assert_eq!(s.upscale.temporal, Some(true));
    assert_eq!(s.fraction(Field::Upscale), 1.0);
}

#[test]
fn lowering_the_scale_turns_upscaling_on_until_the_player_chooses() {
    let mut s = Settings::default();
    assert!(!s.upscale.temporal());
    s.upscale.scale = Some(65);
    assert!(s.upscale.temporal());
    assert!(!s.upscale.blurry());
    s.upscale.temporal = Some(true);
    s.toggle(Field::Upscale);
    s.upscale.scale = Some(50);
    assert!(!s.upscale.temporal() && s.upscale.blurry());
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale, s.upscale);
}

#[test]
fn automatic_scale_follows_the_client_and_survives_saving() {
    let mut s = Settings::default();
    assert_eq!(s.upscale.scale, Some(100), "没选过时仍是原生分辨率");
    s.set_fraction(Field::RenderScale, 1.0);
    assert_eq!((s.upscale.scale, s.upscale.scale()), (None, 100));
    assert!(!s.upscale.temporal());
    s.upscale.auto_scale = 67;
    assert_eq!(s.upscale.scale(), 67);
    assert!(s.upscale.temporal());
    assert_eq!(s.fraction(Field::RenderScale), 1.0);
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!((back.upscale.scale, back.upscale.auto_scale), (None, 100));
}

#[test]
fn smoothing_uses_general_until_the_player_turns_it_off() {
    assert_eq!(Settings::default().upscale.method, UpscaleMethod::General);
    let mut s =
        Settings::from_json(r#"{"shaders":"high","upscale":{"method":"xess_sr"}}"#).unwrap();
    assert_eq!(s.upscale.method, UpscaleMethod::General);
    assert_eq!(s.upscale.temporal, None);
    assert!(s.upscale.temporal());
    s.toggle(Field::Upscale);
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale.temporal, Some(false));
    assert!(!back.upscale.temporal());
}

#[test]
fn generating_frames_brings_upscaling_along() {
    let mut s = Settings::default();
    assert!(!s.upscale.generating(), "默认不插帧");
    s.toggle(Field::FrameGen);
    assert!(s.upscale.generating() && s.upscale.temporal());
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale, s.upscale);
    s.toggle(Field::Upscale);
    assert!(!s.upscale.generating(), "没有运动信息，插不了");
    s.toggle(Field::FrameGen);
    assert!(s.upscale.generating());
    s.toggle(Field::FrameGen);
    assert!(!s.upscale.generating() && s.upscale.temporal());
}

#[test]
fn direct_legacy_values_cannot_reactivate_model_restrictions() {
    for method in [UpscaleMethod::Ai, UpscaleMethod::Neural] {
        let u = UpscaleSettings {
            method,
            temporal: Some(true),
            generate: true,
            ..Default::default()
        };
        assert!(u.generating());
        assert_eq!(u.scale(), 100);
        assert_eq!(u.sharpness(), 0.3);
    }
}
