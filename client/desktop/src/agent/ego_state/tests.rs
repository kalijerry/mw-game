//! `ego_state` 的测试。

use super::*;

#[test]
fn coords_visibility_requires_debug_or_compass_or_map() {
    assert!(!coords_visible_flags(false, false, false));
    assert!(coords_visible_flags(true, false, false));
    assert!(coords_visible_flags(false, true, false));
    assert!(coords_visible_flags(false, false, true));
}

#[test]
fn weather_name_maps_builtins_and_custom_ids() {
    assert_eq!(weather_name(""), "");
    assert_eq!(weather_name("base:clear"), "晴朗");
    assert_eq!(weather_name("base:rain"), "降雨");
    assert_eq!(weather_name("base:thunder"), "雷暴");
    assert_eq!(weather_name("custom:sand_storm"), "sand storm");
}

#[test]
fn coord_triplet_distinguishes_eye_feet_and_display_rounding() {
    let feet = glam::DVec3::new(-246.3, 77.6, -247.6);
    let eye = feet + glam::DVec3::Y * 1.62;
    let (eye_cell, feet_cell, display) = player_coord_triplet(feet, eye);
    assert_eq!(eye_cell, [-247, 79, -248]);
    assert_eq!(feet_cell, [-247, 77, -248]);
    assert_eq!(display, [-246, 78, -248]);
}
