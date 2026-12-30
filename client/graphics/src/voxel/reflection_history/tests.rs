//! 静态反射先用完整样本积累历史。任何一次失效都必须在本帧恢复全采样。
use super::{History, Progress, Sampling, Snapshot};
use crate::upscale::Method;
use crate::voxel::pack::{Tier, BUILTIN_HIGH, BUILTIN_TOP};
use glam::{DVec3, Mat4};
use mw_scene::voxel::sky::DayCycle;

#[test]
fn startup_flags_select_the_same_sampling_mode_for_frames_and_shader() {
    let cases = [
        (None, None, Sampling::Layered, true),
        (None, Some("1"), Sampling::Layered, true),
        (Some("1"), Some("1"), Sampling::Layered, true),
        (Some("0"), None, Sampling::Full, false),
        (Some("0"), Some("0"), Sampling::Full, false),
        (Some("0"), Some("1"), Sampling::Stationary, false),
    ];
    for (path_reuse, reflection_history, expected, rotates) in cases {
        let sampling = Sampling::from_flags(path_reuse, reflection_history);
        assert_eq!(sampling, expected);
        let top = sampling.source(BUILTIN_TOP, Tier::Top);
        assert!(top.contains(&format!("const PATH_REUSE = {rotates};")));
        assert_eq!(sampling.source(BUILTIN_HIGH, Tier::High), BUILTIN_HIGH);
    }
}

#[test]
fn full_samples_before_reuse_and_after_each_break() {
    let mut progress = Progress::default();
    for _ in 0..2 {
        for _ in 0..8 {
            assert!(!progress.advance(true));
        }
        assert!(progress.advance(true));
        assert!(!progress.advance(false));
    }
}

#[test]
fn short_pauses_do_not_add_up_and_long_holds_do_not_wrap() {
    let mut progress = Progress::default();
    for _ in 0..4 {
        for _ in 0..7 {
            assert!(!progress.advance(true));
        }
        assert!(!progress.advance(false));
    }
    for _ in 0..8 {
        assert!(!progress.advance(true));
    }
    for _ in 0..512 {
        assert!(progress.advance(true));
    }
    assert!(!progress.advance(false));
}

fn stationary() -> Snapshot {
    Snapshot {
        eye: DVec3::ZERO,
        camera: Mat4::IDENTITY,
        sizes: [[1280, 720], [1920, 1080]],
        revisions: [1, 2, 3, 4],
        sky: DayCycle::new(0.5).state(),
        environment: Default::default(),
        effects: Default::default(),
        held: [0.; 4],
        tracing: Default::default(),
        method: Method::Own,
    }
}

fn warmed() -> History {
    let mut history = History::default();
    for _ in 0..12 {
        history.advance(Some(stationary()));
    }
    assert!(history.advance(Some(stationary())));
    history
}

#[test]
fn changed_input_demands_full_sampling_on_the_same_frame() {
    let changes: &[fn(&mut Snapshot)] = &[
        |s| s.eye.x += 0.01,
        |s| s.camera = Mat4::from_rotation_y(1.5),
        |s| s.sizes[0][0] += 8,
        |s| s.sizes[1][1] += 8,
        |s| s.revisions[0] += 1,
        |s| s.revisions[1] += 1,
        |s| s.revisions[2] += 1,
        |s| s.revisions[3] += 1,
        |s| s.sky.wet = 0.5,
        |s| s.effects = s.effects.without(super::Effects::LAMP),
        |s| s.environment.ambient_occlusion = Some(0.3),
        |s| s.held[3] = 1.,
        |s| s.tracing.rays = 1,
        |s| s.method = Method::General,
    ];
    for (index, change) in changes.iter().enumerate() {
        let mut next = stationary();
        change(&mut next);
        let mut history = warmed();
        assert!(!history.advance(Some(next)), "input {index}");
        assert!(!history.advance(Some(stationary())));
    }
}

#[test]
fn missing_frame_discards_an_otherwise_matching_view() {
    let mut history = warmed();
    assert!(!history.advance(None));
    assert!(!history.advance(Some(stationary())));
}

#[test]
fn walking_and_daylight_keep_layers_but_cuts_and_new_grids_restart_them() {
    let mut history = History::default();
    let sample = |frame: u32| {
        let mut s = stationary();
        s.camera =
            Mat4::perspective_rh(1., 1., 0.1, 100.) * Mat4::from_rotation_y(frame as f32 * 0.01);
        s.eye.x = f64::from(frame) * 0.1;
        s.sky = DayCycle::new(0.5 + frame as f32 * 0.0001).state();
        s.revisions[2] += u64::from(frame);
        s
    };
    for frame in 0..12 {
        assert_eq!(
            history.moving(Some(sample(frame))),
            frame > u32::from(super::WARMUP)
        );
    }
    let mut turned = sample(12);
    turned.camera *= Mat4::from_rotation_y(1.);
    assert!(!history.moving(Some(turned)));
    for frame in 13..25 {
        history.moving(Some(sample(frame)));
    }
    assert!(history.moving(Some(sample(25))));
    let mut replaced = sample(26);
    replaced.revisions[1] += 1;
    assert!(!history.moving(Some(replaced)));
    assert!(!history.moving(None));
    assert!(!history.moving(Some(sample(27))));
}

#[test]
fn hit_stamps_are_adjacent_only_in_continuously_unchanged_frames() {
    let scene = stationary();
    let mut history = History::default();
    for _ in 0..=super::WARMUP {
        history.advance_hits(Some(&scene));
        assert_eq!(history.hit_stamp(), 0);
    }
    history.advance_hits(Some(&scene));
    let first = history.hit_stamp();
    assert!(first > 1);
    history.advance_hits(Some(&scene));
    assert_eq!(history.hit_stamp(), first + 1);

    history.advance_hits(None);
    assert_eq!(history.hit_stamp(), 0);
    for _ in 0..=super::WARMUP {
        history.advance_hits(Some(&scene));
        assert_eq!(history.hit_stamp(), 0);
    }
    history.advance_hits(Some(&scene));
    assert!(history.hit_stamp() > first + 2);
}

#[test]
fn hit_geometry_survives_lighting_changes_but_not_voxel_edits() {
    let mut scene = stationary();
    let mut history = History::default();
    for _ in 0..=(super::WARMUP + 1) {
        history.advance_hits(Some(&scene));
    }
    let before = history.hit_stamp();
    assert!(before > 1);

    scene.sky = DayCycle::new(0.6).state();
    scene.held[3] = 0.7;
    history.advance_hits(Some(&scene));
    assert_eq!(history.hit_stamp(), before + 1);

    scene.revisions[2] += 1;
    history.advance_hits(Some(&scene));
    assert_eq!(history.hit_stamp(), 0);
}
