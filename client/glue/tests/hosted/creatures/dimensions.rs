//! 钉了认不得的生成器的维度开不了服。
use crate::view;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_save::manage::set_record;
use std::path::PathBuf;

const NETHER: &str = "base:nether";

/// 超平坦主世界外加一个按 `preset` 生成的下层维度。
fn two_dimensions(preset: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(2026)
    };
    let [x, y, z] = create_world_with(&dir, &spec).unwrap();
    let spawn = format!("{x} {y} {z}");
    for (key, value) in [
        ("dimensions", NETHER),
        ("dim.base-nether.generator.version", "1"),
        ("dim.base-nether.generator.preset", preset),
        ("dim.base-nether.spawn", spawn.as_str()),
    ] {
        set_record(&dir, key, value).unwrap();
    }
    (tmp, dir)
}

#[test]
fn a_dimension_pinned_to_an_unknown_generator_refuses_to_open() {
    let (_tmp, dir) = two_dimensions("nope");
    assert!(Stepper::open(&dir, view()).is_err());
}
