//! Unit tests for `environment.json` parsing, layering, diffing, and sky application.

use super::*;
use crate::voxel::sky::DayCycle;

#[test]
fn default_pack_environment_parses_and_diffs_to_empty() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../assets/packs/default/environment.json"
    );
    let text = std::fs::read_to_string(path).expect("default environment.json");
    let env = EnvironmentPack::parse(&text).expect("valid environment.json");
    assert!(!env.is_empty());
    assert!(env.diff_from(&env).is_empty());
    let base_sky = DayCycle::new(0.5).state();
    let mut sky = base_sky;
    env.diff_from(&env).apply_to_sky(&mut sky);
    assert_eq!(sky, base_sky);
    assert_eq!(env.diff_from(&env).fog_range([90.0, 150.0]), [90.0, 150.0]);
}

#[test]
fn partial_overlay_overrides_only_specified_fields() {
    let base = EnvironmentPack::parse(
        r##"{"sky":{"day":"#8fb8e8","night":"#10142a"},"fog":{"color":"#a9bde0","start":0.6,"end":1.0}}"##,
    )
    .unwrap();
    let top =
        EnvironmentPack::parse(r##"{"sky":{"day":"#ff6622"},"water_color":"#1188aa"}"##).unwrap();
    let mut merged = base;
    merged.merge_overlay(&top);
    let diff = merged.diff_from(&base);
    assert!(diff.sky.day.is_some());
    assert!(diff.sky.night.is_none());
    assert!(diff.fog.color.is_none());
    assert_eq!(diff.water_color, Some(parse_hex("#1188aa", "w").unwrap()));
}

#[test]
fn custom_sky_and_fog_change_rendered_sky_state() {
    let env = EnvironmentPack::parse(
        r##"{
            "sky":{"day":"#ff5500","dusk":"#ee2288","night":"#050510"},
            "fog":{"color":"#22aa44","start":0.2,"end":0.8}
        }"##,
    )
    .unwrap();
    let base = DayCycle::new(0.5).state();
    let mut modified = base;
    env.apply_to_sky(&mut modified);
    assert_ne!(modified.zenith, base.zenith);
    assert_ne!(modified.horizon, base.horizon);
    assert_ne!(modified.fog, base.fog);
    assert!(modified.zenith[0] > modified.zenith[2]);
    let [start, end] = env.fog_range([90.0, 200.0]);
    assert!((start - 40.0).abs() < 1e-4);
    assert!((end - 160.0).abs() < 1e-4);
}

#[test]
fn invalid_environment_values_are_rejected() {
    for bad in [
        r##"{"sun_color":"ffe2b0"}"##,
        r##"{"sun_color":"#12345"}"##,
        r##"{"fog":{"start":0.9,"end":0.5}}"##,
        r##"{"fog":{"start":-0.1,"end":0.5}}"##,
        r##"{"ambient_occlusion":1.5}"##,
        r##"{"tone":{"contrast":0.0}}"##,
        r##"{"tone":{"saturation":-1.0}}"##,
    ] {
        assert!(EnvironmentPack::parse(bad).is_err(), "should fail: {bad}");
    }
}
