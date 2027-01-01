//! 物理相机曝光三角、测光权重、直方图测光与滤镜的纯数学单元测试。

use super::*;

#[test]
fn m_p_a_s_modes_match_target_brightness_on_fixed_luma() {
    let luma = 0.36;
    let auto_gain = solve_exposure(CameraExposure::default(), luma, 0.0).gain;
    let p = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Program,
            ..Default::default()
        },
        luma,
        0.0,
    );
    let a = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Aperture,
            aperture: 5.6,
            auto_iso: true,
            ..Default::default()
        },
        luma,
        0.0,
    );
    let s = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Shutter,
            shutter: 1.0 / 250.0,
            auto_iso: true,
            ..Default::default()
        },
        luma,
        0.0,
    );
    let m_auto_iso = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Manual,
            aperture: 4.0,
            shutter: 1.0 / 125.0,
            auto_iso: true,
            ..Default::default()
        },
        luma,
        0.0,
    );
    for (name, res) in [("P", p), ("A", a), ("S", s), ("M+AutoISO", m_auto_iso)] {
        assert!(
            (res.gain - auto_gain).abs() < 0.03,
            "{name}: got gain {} vs auto {}",
            res.gain,
            auto_gain
        );
        let out = luma * res.gain;
        assert!(
            (out - TARGET_MID_LUMA).abs() < 0.015,
            "{name}: output {out} far from mid gray"
        );
    }
}

#[test]
fn nd_and_cpl_filters_attenuate_manual_and_compensate_in_auto() {
    let base = CameraExposure {
        mode: ExposureMode::Manual,
        aperture: 4.0,
        shutter: 1.0 / 125.0,
        iso: 100.0,
        ..Default::default()
    };
    let g0 = solve_exposure(base, 0.36, 0.0).gain;
    let nd4 = solve_exposure(
        CameraExposure {
            nd_stops: 4,
            ..base
        },
        0.36,
        0.0,
    )
    .gain;
    let nd20 = solve_exposure(
        CameraExposure {
            nd_stops: 20,
            ..base
        },
        0.36,
        0.0,
    )
    .gain;
    let cpl = solve_exposure(
        CameraExposure {
            cpl_enabled: true,
            ..base
        },
        0.36,
        0.0,
    )
    .gain;
    assert!((g0 / nd4 - 16.0).abs() < 1e-3);
    assert!((g0 / nd20 - (20.0f32).exp2()).abs() < 2.0);
    assert!((g0 / cpl - CPL_LOSS_STOPS.exp2()).abs() < 1e-3);

    // A 档开 ND 滤镜后自动延长快门补偿亮度。
    let a_plain = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Aperture,
            nd_stops: 0,
            ..Default::default()
        },
        0.36,
        0.0,
    );
    let a_nd = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Aperture,
            nd_stops: 2,
            ..Default::default()
        },
        0.36,
        0.0,
    );
    assert!((a_nd.shutter / a_plain.shutter - 4.0).abs() < 0.05);
    assert!((a_nd.gain - a_plain.gain).abs() < 0.02);
}

#[test]
fn metering_zones_and_histogram_resist_sun_and_black_walls() {
    assert_eq!(meter_weight(MeterMode::Average, [0.05, 0.05], -3.0), 1.0);
    assert_eq!(meter_weight(MeterMode::Spot, [0.5, 0.5], 0.0), 1.0);
    assert_eq!(meter_weight(MeterMode::Spot, [0.65, 0.5], 0.0), 0.0);
    assert_eq!(meter_weight(MeterMode::Partial, [0.65, 0.5], 0.0), 1.0);
    assert_eq!(meter_weight(MeterMode::Partial, [0.8, 0.5], 0.0), 0.0);
    assert!(
        meter_weight(MeterMode::HighlightWeighted, [0.5, 0.5], 3.0)
            > meter_weight(MeterMode::HighlightWeighted, [0.5, 0.5], -3.0) * 5.0
    );

    // 5% 极亮太阳 + 95% 正常墙面：直方图测光结果应贴近墙面 0.36。
    let mut with_sun = vec![(0.36f32.log2(), 1.0); 95];
    with_sun.extend(vec![(500.0f32.log2(), 1.0); 5]);
    let sun_luma = histogram_luma(&with_sun);
    assert!(sun_luma > 0.25 && sun_luma < 0.6, "sun_luma={sun_luma}");

    // 60% 大面积黑墙 + 40% 亮面：直方图测光不被黑墙拖垮。
    let mut with_wall = vec![(0.36f32.log2(), 1.0); 40];
    with_wall.extend(vec![(0.0005f32.log2(), 1.0); 60]);
    let wall_luma = histogram_luma(&with_wall);
    assert!(wall_luma > 0.18 && wall_luma < 0.6, "wall_luma={wall_luma}");

    // 均匀黑夜仍如实测得暗亮度。
    let night = vec![(0.005f32.log2(), 1.0); 64];
    let night_luma = histogram_luma(&night);
    assert!(
        night_luma > 0.003 && night_luma < 0.009,
        "night_luma={night_luma}"
    );
}

#[test]
fn cpl_suppresses_brewster_reflections_at_ninety_degrees() {
    assert_eq!(cpl_reflect_factor(0.6, false, 90.0), 1.0);
    assert!((cpl_reflect_factor(0.6, true, 0.0) - 1.0).abs() < 1e-4);
    let brewster_90 = cpl_reflect_factor(0.6, true, 90.0);
    let normal_90 = cpl_reflect_factor(1.0, true, 90.0);
    assert!(brewster_90 < 0.15, "brewster_90={brewster_90}");
    assert!((normal_90 - 1.0).abs() < 1e-3, "normal_90={normal_90}");
}

#[test]
fn auto_iso_and_min_shutter_limits_are_respected() {
    let dark = solve_exposure(
        CameraExposure {
            mode: ExposureMode::Aperture,
            aperture: 8.0,
            auto_iso: true,
            auto_iso_max: 800.0,
            min_shutter: 1.0 / 30.0,
            ..Default::default()
        },
        0.002,
        0.0,
    );
    assert!(dark.shutter <= 1.0 / 30.0 + 1e-5);
    assert!(dark.iso <= 800.0 + 1e-3);
}
