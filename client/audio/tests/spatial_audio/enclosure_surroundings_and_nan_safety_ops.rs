//! 从 `spatial_audio` 拆出：`enclosure_surroundings_and_nan_safety`、`mode_propagates_ui_bypasses_and_set_right_stays_compatible`、`sounds_are_placed_the_same_far_from_the_origin`。

use super::*;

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
