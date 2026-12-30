//! 静态反射先用完整样本积累历史。任何一次失效都必须在本帧恢复全采样。
use super::{History, Progress, Snapshot};
use crate::upscale::Method;
use glam::{DVec3, Mat4};
use mw_scene::voxel::sky::DayCycle;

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
        revisions: [1, 2, 3, 4, 5],
        sky: DayCycle::new(0.5).state(),
        environment: Default::default(),
        effects: Default::default(),
        held: [0.; 4],
        tracing: Default::default(),
        method: Method::Own,
        parts: 0,
        lamps: Vec::new(),
    }
}

fn warmed() -> History {
    let mut history = History::default();
    for _ in 0..12 {
        history.advance(Some(stationary()), true, false).0;
    }
    assert!(history.advance(Some(stationary()), true, false).0);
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
        |s| s.revisions[4] += 1,
        |s| s.sky.wet = 0.5,
        |s| s.effects = s.effects.without(super::Effects::LAMP),
        |s| s.environment.ambient_occlusion = Some(0.3),
        |s| s.held[3] = 1.,
        |s| s.tracing.rays = 1,
        |s| s.method = Method::General,
        |s| s.parts += 1,
    ];
    for (index, change) in changes.iter().enumerate() {
        let mut next = stationary();
        change(&mut next);
        let mut history = warmed();
        assert!(!history.advance(Some(next), true, false).0, "input {index}");
        assert!(!history.advance(Some(stationary()), true, false).0);
    }
}

#[test]
fn missing_frame_discards_an_otherwise_matching_view() {
    let mut history = warmed();
    assert!(!history.advance(None, true, false).0);
    assert!(!history.advance(Some(stationary()), true, false).0);
}

#[test]
fn unchanged_parts_allow_only_path_history() {
    let mut history = History::default();
    for _ in 0..12 {
        assert!(!history.advance(Some(stationary()), false, true).0);
    }
    assert_eq!(
        history.advance(Some(stationary()), false, true),
        (false, true)
    );
    let mut changed = stationary();
    changed.parts += 1;
    assert_eq!(history.advance(Some(changed), false, true), (false, false));
}
