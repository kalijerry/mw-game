//! 三维声场方向、仰角、近场展开、空气吸收、封闭度混响与全景模式的集成测试。

use mw_audio::{
    Channel, Cue, ListenerPose, Mixer, Play, Sound, SoundTable, Space, SpatialMode, Surface,
    Surroundings,
};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI};

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f32; 3]) -> f32 {
    a[0].hypot(a[2]).hypot(a[1])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn assert_vec_close(actual: [f32; 3], expected: [f32; 3], eps: f32, label: &str) {
    for i in 0..3 {
        assert!(
            (actual[i] - expected[i]).abs() <= eps,
            "{label}: actual={actual:?}, expected={expected:?}"
        );
    }
}

fn new_mixer() -> Mixer {
    let mut m = Mixer::new(SoundTable::default());
    m.set_listener(Some([0.0, 0.0, 0.0]));
    m
}

fn emit_stone(mixer: &mut Mixer, pos: [f64; 3]) -> Play {
    mixer.tick(200);
    mixer
        .submit(Cue::new(Sound::Break(Surface::Stone)).at(pos))
        .unwrap()
}

#[test]
fn spatial_mode_keys_round_trip_and_default_to_auto() {
    assert_eq!(SpatialMode::default(), SpatialMode::Auto);
    for (mode, key) in [
        (SpatialMode::Auto, "auto"),
        (SpatialMode::Binaural, "binaural"),
        (SpatialMode::Surround, "surround"),
        (SpatialMode::Stereo, "stereo"),
    ] {
        assert_eq!(mode.key(), key);
        assert_eq!(SpatialMode::from_key(key), Some(mode));
    }
    assert_eq!(SpatialMode::from_key("unknown"), None);
    assert_eq!(
        SpatialMode::from_key("unknown").unwrap_or_default(),
        SpatialMode::Auto
    );
    assert_eq!(SpatialMode::from_key("AUTO"), None);
    assert_eq!(SpatialMode::ALL.len(), 4);
}

#[test]
fn listener_pose_from_look_is_orthonormal_and_matches_look_convention() {
    let default = ListenerPose::default();
    assert_vec_close(default.forward, [0.0, 0.0, -1.0], 1e-6, "default forward");
    assert_vec_close(default.right, [1.0, 0.0, 0.0], 1e-6, "default right");
    assert_vec_close(default.up, [0.0, 1.0, 0.0], 1e-6, "default up");

    for yaw in [0.0, FRAC_PI_2, PI, -FRAC_PI_4] {
        for pitch in [-FRAC_PI_4, 0.0, FRAC_PI_4] {
            let p = ListenerPose::from_look(yaw, pitch);
            assert!((len(p.forward) - 1.0).abs() < 1e-5, "forward len");
            assert!((len(p.right) - 1.0).abs() < 1e-5, "right len");
            assert!((len(p.up) - 1.0).abs() < 1e-5, "up len");
            assert!(dot(p.forward, p.right).abs() < 1e-5, "f·r");
            assert!(dot(p.forward, p.up).abs() < 1e-5, "f·u");
            assert!(dot(p.right, p.up).abs() < 1e-5, "r·u");
            assert_vec_close(cross(p.right, p.forward), p.up, 1e-5, "right×forward=up");
        }
    }

    let east = ListenerPose::from_look(FRAC_PI_2, 0.0);
    assert_vec_close(east.forward, [1.0, 0.0, 0.0], 1e-5, "yaw=pi/2 forward");
    assert_vec_close(east.right, [0.0, 0.0, 1.0], 1e-5, "yaw=pi/2 right");
    let south = ListenerPose::from_look(PI, 0.0);
    assert_vec_close(south.forward, [0.0, 0.0, 1.0], 1e-5, "yaw=pi forward");
    assert_vec_close(south.right, [-1.0, 0.0, 0.0], 1e-5, "yaw=pi right");

    assert_eq!(ListenerPose::from_look(f32::NAN, f32::INFINITY), default);
    assert_eq!(ListenerPose::from_right_xz([0.0, 0.0]), default);
    assert_eq!(ListenerPose::from_right_xz([f32::NAN, 1.0]), default);
    assert_eq!(
        ListenerPose::from_basis([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        default
    );
    let ortho = ListenerPose::from_basis([0.0, 0.0, -2.0], [2.0, 0.0, -1.0], [0.0, 5.0, 0.0]);
    assert_vec_close(ortho.forward, [0.0, 0.0, -1.0], 1e-5, "basis forward");
    assert_vec_close(ortho.right, [1.0, 0.0, 0.0], 1e-5, "basis right");
    assert_vec_close(ortho.up, [0.0, 1.0, 0.0], 1e-5, "basis up");
}

#[test]
fn local_direction_projects_cardinal_vertical_and_pitched_sources() {
    let mut m = new_mixer();
    let cases = [
        ([0.0, 0.0, -5.0], [0.0, 0.0, 1.0], "front"),
        ([0.0, 0.0, 5.0], [0.0, 0.0, -1.0], "back"),
        ([5.0, 0.0, 0.0], [1.0, 0.0, 0.0], "right"),
        ([-5.0, 0.0, 0.0], [-1.0, 0.0, 0.0], "left"),
        ([0.0, 5.0, 0.0], [0.0, 1.0, 0.0], "above"),
        ([0.0, -5.0, 0.0], [0.0, -1.0, 0.0], "below"),
    ];
    for (pos, expected, label) in cases {
        let p = emit_stone(&mut m, pos);
        assert!(p.space.positioned, "{label}");
        assert!((p.space.distance - 5.0).abs() < 1e-5, "{label} distance");
        assert_vec_close(p.space.dir, expected, 1e-5, label);
        assert!((len(p.space.dir) - 1.0).abs() < 1e-5, "{label} unit dir");
    }

    // 抬头 45° 看头顶声源；低头 45° 看正前方水平声源。
    m.set_look(0.0, FRAC_PI_4);
    let up = emit_stone(&mut m, [0.0, 5.0, 0.0]);
    assert_vec_close(
        up.space.dir,
        [0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2],
        1e-5,
        "pitch up",
    );
    m.set_look(0.0, -FRAC_PI_4);
    let ahead = emit_stone(&mut m, [0.0, 0.0, -5.0]);
    assert_vec_close(
        ahead.space.dir,
        [0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2],
        1e-5,
        "pitch down",
    );
}

#[test]
fn near_field_spread_transitions_smoothly_without_ear_jump() {
    let mut m = new_mixer();
    let mut prev = 1.1;
    for d in [0.0, 0.01, 0.25, 0.75, 1.25, 1.5, 3.0, 10.0] {
        let p = emit_stone(&mut m, [d, 0.0, 0.0]);
        assert!((0.0..=1.0).contains(&p.space.spread));
        assert!(p.space.spread <= prev + 1e-6, "spread 应随距离单调不增");
        if d <= 0.01 {
            assert!(p.space.spread > 0.99, "贴耳时应几乎全向展开");
        }
        if d == 0.0 {
            assert_vec_close(p.space.dir, [0.0, 0.0, 1.0], 1e-6, "coincident dir");
            assert_eq!(p.space.spread, 1.0);
        }
        if d >= 1.5 {
            assert_eq!(p.space.spread, 0.0, "远场收窄为点声源");
        }
        prev = p.space.spread;
    }
    let eps_right = emit_stone(&mut m, [0.01, 0.0, 0.0]);
    assert!(eps_right.space.pan.abs() < 0.01);
}

#[test]
fn air_absorption_drops_monotonically_with_distance() {
    let mut m = new_mixer();
    for d in [0.5, 4.0, 8.0] {
        m.tick(200);
        let p = m.submit(Cue::new(Sound::Horn).at([0.0, 0.0, -d])).unwrap();
        assert_eq!(p.space.air_absorption_hz, None, "近距离 {d} 不做空气吸收");
    }
    let mut prev_hz = f32::INFINITY;
    for d in [10.0, 16.0, 28.0, 44.0, 64.0, 80.0] {
        m.tick(1_500);
        let p = m.submit(Cue::new(Sound::Horn).at([0.0, 0.0, -d])).unwrap();
        let hz = p.space.air_absorption_hz.expect("远距离应有空气吸收");
        assert!(
            hz.is_finite() && hz > 0.0 && hz <= prev_hz + 1e-4,
            "d={d} hz={hz}"
        );
        prev_hz = hz;
    }
}

#[test]
fn enclosure_surroundings_and_nan_safety() {
    let mut m = new_mixer();
    let open = emit_stone(&mut m, [3.0, 0.0, 0.0]);
    assert_eq!(open.space.reverb_mix, 0.0);
    assert!(!open.space.room);

    m.set_surroundings(Surroundings {
        underwater: false,
        sheltered: true,
    });
    let sheltered = emit_stone(&mut m, [3.0, 0.0, 0.0]);
    assert!(sheltered.space.room && sheltered.space.reverb_mix > 0.0);

    m.set_enclosure(0.9);
    let cave = emit_stone(&mut m, [3.0, 0.0, 0.0]);
    assert!(cave.space.reverb_mix > sheltered.space.reverb_mix);

    m.set_surroundings(Surroundings {
        underwater: true,
        sheltered: true,
    });
    let underwater = emit_stone(&mut m, [3.0, 0.0, 0.0]);
    assert_eq!(underwater.space.cutoff_hz, Some(800.0));
    assert!(underwater.space.reverb_mix < cave.space.reverb_mix);

    m.set_enclosure(f32::NAN);
    m.set_surroundings(Surroundings::default());
    assert_eq!(emit_stone(&mut m, [3.0, 0.0, 0.0]).space.reverb_mix, 0.0);

    m.set_enclosure(f32::INFINITY);
    let inf_enc = emit_stone(&mut m, [3.0, 0.0, 0.0]);
    assert!(inf_enc.space.reverb_mix.is_finite() && inf_enc.space.reverb_mix <= 0.85);

    // 非有限坐标：有距离上限的音效被衰减拦截，无距离上限的音效也不污染 Space。
    m.tick(200);
    assert!(m
        .submit(Cue::new(Sound::Break(Surface::Stone)).at([f64::NAN, 0.0, f64::INFINITY]))
        .is_none());
    m.tick(200);
    let nan_pos = m
        .submit_id(
            "pack:global",
            Channel::Blocks,
            Some([f64::NAN, 0.0, f64::INFINITY]),
            1.0,
            1.0,
        )
        .unwrap();
    assert!(!nan_pos.space.positioned);
    assert_eq!(nan_pos.space.dir, [0.0, 0.0, 1.0]);
    assert_eq!(nan_pos.space.air_absorption_hz, None);
    assert!(nan_pos.space.pan.is_finite());
}

#[test]
fn mode_propagates_ui_bypasses_and_set_right_stays_compatible() {
    let mut m = new_mixer();
    m.set_spatial_mode(SpatialMode::Surround);
    assert_eq!(m.spatial_mode(), SpatialMode::Surround);
    m.set_surroundings(Surroundings {
        underwater: true,
        sheltered: true,
    });
    m.set_enclosure(1.0);

    let ui = m
        .submit(Cue::new(Sound::Click).at([20.0, 5.0, -20.0]))
        .unwrap();
    assert_eq!(ui.space.mode, SpatialMode::Surround);
    assert!(!ui.space.positioned);
    assert_eq!(ui.space.pan, 0.0);
    assert_eq!(ui.space.cutoff_hz, None);
    assert_eq!(ui.space.air_absorption_hz, None);
    assert_eq!(ui.space.reverb_mix, 0.0);
    assert!(!ui.space.room);

    // 旧 set_right 接口保持兼容：面向 +X（right = (0, 1)）时，+Z 在右侧。
    m.set_surroundings(Surroundings::default());
    m.set_enclosure(0.0);
    m.set_right([0.0, 1.0]);
    let sfx = emit_stone(&mut m, [0.0, 0.0, 6.0]);
    assert_eq!(sfx.space.mode, SpatialMode::Surround);
    assert!(sfx.space.pan > 0.5);
    assert_vec_close(sfx.space.dir, [1.0, 0.0, 0.0], 1e-5, "set_right compat");
    assert_eq!(Space::default().mode, SpatialMode::Auto);
}

/// 离世界原点再远，声音的方位和大小都一样。
#[test]
fn sounds_are_placed_the_same_far_from_the_origin() {
    let near = emit_stone(&mut new_mixer(), [3.5, 1.0, -2.0]);
    for far in [99_999_990_000.0, -99_999_990_000.0] {
        let mut m = new_mixer();
        m.set_listener(Some([far, 0.0, far]));
        let heard = emit_stone(&mut m, [far + 3.5, 1.0, far - 2.0]);
        assert_eq!(heard.volume, near.volume);
        assert_eq!(heard.space, near.space);
    }
}
