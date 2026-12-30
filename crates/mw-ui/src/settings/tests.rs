//! 设置默认值、收敛与滑块往返测试。

use super::*;

#[test]
fn detail_distance_slider_round_trips_and_is_clamped() {
    let mut s = Settings::default();
    for d in [2, 10, 32] {
        s.detail_distance = d;
        let t = s.fraction(Field::DetailDistance);
        s.detail_distance = 5;
        s.set_fraction(Field::DetailDistance, t);
        assert_eq!(s.detail_distance, d);
    }
    let s = Settings::from_json(r#"{"detail_distance": 99}"#).unwrap();
    assert_eq!(s.detail_distance, 64);
    assert_eq!(Settings::from_json("{}").unwrap().detail_distance, 10);
    assert_eq!(s.value_text(Field::DetailDistance), "64 区块");
}

#[test]
fn simulation_distance_defaults_clamps_and_round_trips() {
    let mut s = Settings::default();
    assert_eq!(s.render_distance, 12);
    assert_eq!(s.simulation_distance, 8);
    for d in [4, 6, 8, 12] {
        s.simulation_distance = d;
        let t = s.fraction(Field::SimulationDistance);
        s.simulation_distance = 5;
        s.set_fraction(Field::SimulationDistance, t);
        assert_eq!(s.simulation_distance, d);
    }
    // 旧 JSON 缺省字段按 min(render_distance, 8) 补齐并经 clamped 收敛。
    assert_eq!(Settings::from_json("{}").unwrap().simulation_distance, 8);
    assert_eq!(
        Settings::from_json(r#"{"render_distance": 16}"#)
            .unwrap()
            .simulation_distance,
        8
    );
    assert_eq!(
        Settings::from_json(r#"{"render_distance": 6}"#)
            .unwrap()
            .simulation_distance,
        6
    );
    assert_eq!(
        Settings::from_json(r#"{"render_distance": 3}"#)
            .unwrap()
            .simulation_distance,
        3
    );
    // 越界值被收敛在 4..=render_distance；render_distance < 4 时跟随 render_distance。
    assert_eq!(
        Settings::from_json(r#"{"render_distance": 10, "simulation_distance": 2}"#)
            .unwrap()
            .simulation_distance,
        4
    );
    assert_eq!(
        Settings::from_json(r#"{"render_distance": 10, "simulation_distance": 20}"#)
            .unwrap()
            .simulation_distance,
        10
    );
    let tiny = Settings::from_json(r#"{"render_distance": 2, "simulation_distance": 8}"#).unwrap();
    assert_eq!(tiny.simulation_distance, 2);
    assert_eq!(tiny.value_text(Field::SimulationDistance), "2 区块");
    let round = Settings::from_json(&tiny.to_json()).unwrap();
    assert_eq!(round, tiny);
    // 拖动视距低于模拟距离时自动收敛，不越界不除零。
    let mut drag = Settings {
        simulation_distance: 12,
        ..Settings::default()
    };
    drag.set_fraction(Field::RenderDistance, 0.0);
    assert_eq!(drag.render_distance, 2);
    assert_eq!(drag.simulation_distance, 2);
    drag.set_fraction(Field::SimulationDistance, 0.5);
    assert_eq!(drag.simulation_distance, 2);
}

#[test]
fn cap_slider_round_trips_every_step_and_bad_values_fall_back() {
    for cap in FPS_CAPS {
        let mut s = Settings {
            fps_cap: cap,
            ..Settings::default()
        };
        let t = s.fraction(Field::FpsCap);
        s.fps_cap = 1;
        s.set_fraction(Field::FpsCap, t);
        assert_eq!(s.fps_cap, cap);
    }
    let bad = Settings {
        fps_cap: 77,
        ..Settings::default()
    }
    .clamped();
    assert_eq!(bad.fps_cap, 0);
}

#[test]
fn legacy_settings_json_defaults_reduced_motion_false_and_dark_look() {
    let s = Settings::from_json(r#"{"accessibility":{"comfort":true}}"#).unwrap();
    assert!(!s.accessibility.reduced_motion);
    assert!(!s.accessibility.reduces_motion());
    assert_eq!(s.look(), crate::skin::Look::Dark);
    let enabled = Settings::from_json(r#"{"accessibility":{"reduced_motion":true}}"#).unwrap();
    assert!(enabled.accessibility.reduced_motion);
    assert!(enabled.accessibility.reduces_motion());
}
#[test]
fn privacy_mode_defaults_false_toggles_and_round_trips() {
    let mut s = Settings::from_json("{}").unwrap();
    assert!(!s.privacy_mode);
    assert!(Settings::is_toggle(Field::PrivacyMode));
    assert_eq!(s.fraction(Field::PrivacyMode), 0.0);
    s.toggle(Field::PrivacyMode);
    assert!(s.privacy_mode);
    assert_eq!(s.fraction(Field::PrivacyMode), 1.0);
    assert_eq!(
        s.value_text(Field::PrivacyMode),
        crate::i18n::tr("settings.val.on")
    );
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert!(back.privacy_mode);
}

#[test]
fn keep_death_history_defaults_false_toggles_and_round_trips() {
    let mut s = Settings::from_json("{}").unwrap();
    assert!(!s.keep_death_history);
    assert!(Settings::is_toggle(Field::KeepDeathHistory));
    assert_eq!(s.fraction(Field::KeepDeathHistory), 0.0);
    s.toggle(Field::KeepDeathHistory);
    assert!(s.keep_death_history);
    assert_eq!(s.fraction(Field::KeepDeathHistory), 1.0);
    assert_eq!(
        s.value_text(Field::KeepDeathHistory),
        crate::i18n::tr("settings.val.on")
    );
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert!(back.keep_death_history);
}

#[test]
fn occlusion_is_on_even_for_files_saved_while_it_defaulted_off() {
    let old = Settings::from_json(r#"{"occlusion_culling": false}"#).unwrap();
    assert!(old.occlusion_culling);
    let off = Settings::from_json(r#"{"cull_hidden": false}"#).unwrap();
    assert!(!off.occlusion_culling);
}
