//! `case` 的测试。

use super::*;

#[test]
fn missing_top_effects_are_distinct_from_missing_pass_timers() {
    let case = Case::new([1920, 1080], Tier::Top, 0.67, true);
    assert_eq!(case.render_size(), [1286, 724]);
    let pass = |name| PassTime {
        name,
        ms: 0.,
        counts: None,
    };
    let light = pass(mw_radiance::ID);
    let far = pass(mw_horizon::ID);
    assert!(case.missing_effect(&[light]).is_some());
    assert!(case.missing_effect(&[far]).is_some());
    assert!(case.missing_effect(&[far, light]).is_none());
    assert!(case.missing_effect(&[]).is_none());
}

#[test]
fn top_native_temporal_uses_the_game_settings_and_rejects_fallbacks() {
    let plain = Case::new([1920, 1080], Tier::Top, 1., true);
    assert!(!plain.quality().temporal);
    assert!(plain.mismatch(None).is_none());
    let aa = plain.own_upscale();
    let q = aa.quality();
    assert!(q.temporal);
    assert_eq!(
        (q.scale, q.sharpness, q.method),
        (1., 0.3, UpscaleMethod::Own)
    );
    assert!(aa.mismatch(None).is_some());
    assert!(aa.mismatch(Some(UpscaleMethod::General)).is_some());
    assert!(aa.mismatch(Some(UpscaleMethod::Own)).is_none());
    let scaled = Case::new(plain.size, Tier::Top, 0.67, true);
    assert!(scaled.mismatch(Some(UpscaleMethod::Own)).is_some());
    assert!(scaled.mismatch(Some(UpscaleMethod::General)).is_none());
}
