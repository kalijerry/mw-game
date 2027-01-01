//! 日月几何、月光曲线和渲染时钟的约束。
use super::*;
use mw_scene::voxel::sky::DayCycle;

#[test]
fn cinema_only_and_apparent_sizes() {
    for tier in [
        Tier::Baseline,
        Tier::Low,
        Tier::Medium,
        Tier::High,
        Tier::Top,
        Tier::Cinema,
    ] {
        let s = Astronomy::default();
        assert_eq!(s.for_tier(tier, true).is_some(), tier == Tier::Cinema);
        assert!(s.for_tier(tier, false).is_none());
    }
    let enabled = Astronomy {
        enabled: Some(true),
        ..Default::default()
    };
    assert!(enabled.for_tier(Tier::Top, true).is_some());
    assert!(enabled.for_tier(Tier::Medium, true).is_none());
    let [sun, moon] = Disc::Apparent.radii().map(|r| (2. * r).to_degrees());
    assert!((sun - 0.53).abs() < 0.01 && (moon - 0.52).abs() < 0.01);
}

#[test]
fn moonlight_follows_phases_and_wraps() {
    let curve = [0., 0.125, 0.25, 0.375, 0.5].map(moon_gain);
    assert!(curve.windows(2).all(|a| a[0] < a[1]));
    assert_eq!(curve[4], 1.);
    for i in 0..=20 {
        let t = i as f32 / 20.;
        assert!((moon_gain(t) - moon_gain(1. - t)).abs() < 1e-6);
    }
}

#[test]
fn twilight_is_continuous_and_respects_weather() {
    let s = Astronomy {
        twilight: 250,
        ..Default::default()
    };
    let mut prev = -1.;
    for step in 0..=500 {
        let sky = DayCycle::new(step as f32 / 1000.).state();
        let altered = s.stretch(sky);
        assert_eq!(altered.mood, sky.mood);
        let dir = Vec3::from(altered.sun_dir);
        assert!((dir.length() - 1.).abs() < 1e-5);
        assert!(dir.y >= prev);
        prev = dir.y;
        if sky.sun_dir[1].abs() < 0.2 {
            assert!((dir.y * 2.5 - sky.sun_dir[1]).abs() < 1e-6);
        }
    }
}

#[test]
fn the_same_phase_dims_clouds_surface_and_lens_source() {
    use mw_scene::voxel::daylight::{AirModel, Daylight};
    let sky = DayCycle::new(0.).state();
    let illumination = |phase| Daylight::of_air_with_moon(&sky, AirModel::Tuned, moon_gain(phase));
    let [new, half, full] = [0., 0.25, 0.5].map(illumination);
    assert!(!full.by_sun);
    for lights in [
        [
            new.moon.body.light,
            half.moon.body.light,
            full.moon.body.light,
        ],
        [new.main.light, half.main.light, full.main.light],
        [new.cloud, half.cloud, full.cloud],
    ] {
        assert!(lights.windows(2).all(|p| p[0].length() < p[1].length()));
    }
    assert_eq!(full.main.light, Daylight::of(&sky).main.light);
}
