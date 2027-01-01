//! 音频输出层边界、钳制、去异常与确定性集成测试。
//!
//! 覆盖 `mw-audio-out` 纯 CPU 公开 API（`binaural`、`dsp`、`layout`、`limiter`、`surround`）
//! 在异常输入、空输入、零采样率、参数钳制、混响回退与模式自动路由下的行为。

use mw_audio::{Space, SpatialMode};
use mw_audio_out::{binaural, dsp, limiter::Limiter, surround, SpeakerLayout};

const RATE: u32 = 44_100;
const CEILING: f32 = 0.95;

const ALL_LAYOUTS: [SpeakerLayout; 5] = [
    SpeakerLayout::Mono,
    SpeakerLayout::Stereo,
    SpeakerLayout::Quad,
    SpeakerLayout::Surround51,
    SpeakerLayout::Surround71,
];

fn sine(freq: f32, frames: usize, amp: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| (std::f32::consts::TAU * freq * i as f32 / RATE as f32).sin() * amp)
        .collect()
}

fn channel_energy(interleaved: &[f32], channels: usize, ch: usize) -> f32 {
    interleaved
        .chunks_exact(channels)
        .map(|f| f[ch] * f[ch])
        .sum()
}

fn assert_bits_eq(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    for (i, (&x, &y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(x.to_bits(), y.to_bits(), "sample {i}: {x} vs {y}");
    }
}

fn pos_space(dir: [f32; 3], spread: f32) -> Space {
    Space {
        positioned: true,
        dir,
        spread,
        ..Space::default()
    }
}

#[test]
fn layout_default_and_explicit_mode_passthrough() {
    assert_eq!(SpeakerLayout::default(), SpeakerLayout::Stereo);
    let explicit = [
        SpatialMode::Binaural,
        SpatialMode::Surround,
        SpatialMode::Stereo,
    ];
    for layout in ALL_LAYOUTS {
        for mode in explicit {
            assert_eq!(layout.resolve_mode(mode), mode);
        }
    }
}

#[test]
fn binaural_empty_zero_rate_and_non_finite_sanitization() {
    let sp = pos_space([0.6, 0.2, 0.8], 0.25);
    assert!(binaural::render(&[], RATE, 1.0, sp).is_empty());
    assert!(binaural::render(&[0.5; 32], 0, 1.0, sp).is_empty());

    let tone = sine(440.0, 256, 0.4);
    for bad_vol in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let out = binaural::render(&tone, RATE, bad_vol, sp);
        assert!(!out.is_empty() && out.iter().all(|&s| s == 0.0));
    }

    let dirty = [0.2, f32::NAN, -0.3, f32::INFINITY, f32::NEG_INFINITY, 0.1];
    assert!(binaural::render(&dirty, RATE, 0.8, sp)
        .iter()
        .all(|s| s.is_finite()));
}

#[test]
fn binaural_unpositioned_normalization_reverb_clamp_and_determinism() {
    let tone = sine(1_200.0, 512, 0.35);

    let unpos = binaural::render(&tone, RATE, 0.7, Space::default());
    assert_eq!(unpos.len(), tone.len() * 2);
    assert!(unpos.chunks_exact(2).all(|f| f[0] == f[1]));

    let unit = binaural::render(&tone, RATE, 0.7, pos_space([1.0, 0.0, 0.0], 0.0));
    let scaled = binaural::render(&tone, RATE, 0.7, pos_space([10.0, 0.0, 0.0], 0.0));
    assert_bits_eq(&unit, &scaled);

    let rev = |room, reverb_mix| {
        binaural::render(
            &tone,
            RATE,
            0.5,
            Space {
                room,
                reverb_mix,
                ..Space::default()
            },
        )
    };
    assert_bits_eq(&rev(false, 0.85), &rev(false, 2.5));
    assert_bits_eq(&rev(true, f32::NAN), &rev(false, 0.35));
    assert_eq!(rev(false, -0.5).len(), tone.len() * 2);
}

#[test]
fn dsp_empty_zero_rate_auto_routing_and_room_tail() {
    let tone = sine(3_000.0, 256, 0.4);
    for layout in ALL_LAYOUTS {
        let (ch_e, empty) = dsp::render_for_layout(&[], RATE, 1.0, Space::default(), layout);
        assert_eq!(ch_e, layout.channel_count());
        assert!(empty.is_empty());

        let (ch_z, zero) = dsp::render_for_layout(&tone, 0, 1.0, Space::default(), layout);
        assert_eq!(ch_z, layout.channel_count());
        assert!(zero.is_empty());

        let sp_auto = Space {
            mode: SpatialMode::Auto,
            ..pos_space([0.5, 0.0, 0.5], 0.1)
        };
        let sp_explicit = Space {
            mode: layout.resolve_mode(SpatialMode::Auto),
            ..sp_auto
        };
        let (ch_a, out_a) = dsp::render_for_layout(&tone, RATE, 0.6, sp_auto, layout);
        let (ch_x, out_x) = dsp::render_for_layout(&tone, RATE, 0.6, sp_explicit, layout);
        assert_eq!(ch_a, ch_x);
        assert_bits_eq(&out_a, &out_x);

        let (_, zero_vol) = dsp::render_for_layout(&tone, RATE, f32::NAN, sp_auto, layout);
        assert!(zero_vol.iter().all(|&s| s == 0.0));
    }

    let room_st = Space {
        mode: SpatialMode::Stereo,
        room: true,
        pan: 0.25,
        ..Space::default()
    };
    let (ch_s, out_s) = dsp::render_for_layout(&tone, RATE, 0.5, room_st, SpeakerLayout::Stereo);
    let (ch_m, out_m) = dsp::render_for_layout(&tone, RATE, 0.5, room_st, SpeakerLayout::Mono);
    assert_eq!((ch_s, ch_m), (2, 1));
    assert!(out_s.len() > tone.len() * 2 && out_m.len() > tone.len());
    assert!(channel_energy(&out_s[tone.len() * 2..], 2, 0) > 0.0);
    assert!(channel_energy(&out_m[tone.len()..], 1, 0) > 0.0);
}

#[test]
fn dsp_invalid_cutoff_is_ignored_and_valid_cutoff_attenuates() {
    let tone = sine(8_000.0, 1_024, 0.4);
    let base = Space {
        mode: SpatialMode::Stereo,
        ..Space::default()
    };
    let (_, ref_out) = dsp::render_for_layout(&tone, RATE, 0.8, base, SpeakerLayout::Stereo);
    for bad_hz in [0.0, -500.0, f32::NAN, f32::INFINITY] {
        let sp = Space {
            cutoff_hz: Some(bad_hz),
            ..base
        };
        let (_, out) = dsp::render_for_layout(&tone, RATE, 0.8, sp, SpeakerLayout::Stereo);
        assert_bits_eq(&out, &ref_out);
    }

    let muffled = Space {
        cutoff_hz: Some(800.0),
        ..base
    };
    let (_, low_out) = dsp::render_for_layout(&tone, RATE, 0.8, muffled, SpeakerLayout::Stereo);
    assert!(channel_energy(&low_out, 2, 0) < channel_energy(&ref_out, 2, 0) * 0.02);
}

#[test]
fn surround_gains_clamping_degenerate_dirs_and_lfe_tail_isolation() {
    use SpeakerLayout::*;
    assert_eq!(surround::speaker_gains([1.0, 0.5, -0.5], 0.2, Mono), [1.0]);

    let st = |d, s| surround::speaker_gains(d, s, Stereo);
    assert_bits_eq(&st([0.7, 0.0, 0.7], -1.0), &st([0.7, 0.0, 0.7], 0.0));
    let st_one = st([0.7, 0.0, 0.7], 1.0);
    assert_bits_eq(&st([0.7, 0.0, 0.7], 2.0), &st_one);
    assert_bits_eq(&st([0.7, 0.0, 0.7], f32::NAN), &st_one);
    let bad_dir = st([f32::NAN, 0.0, 1.0], 0.0);
    assert!((bad_dir[0] - bad_dir[1]).abs() < 1e-6);

    for layout in [Quad, Surround51, Surround71] {
        let ch = layout.channel_count() as usize;
        let has_lfe = matches!(layout, Surround51 | Surround71);
        let expected = (1.0 / (ch - usize::from(has_lfe)) as f32).sqrt();
        for dir in [[0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            let gains = surround::speaker_gains(dir, 0.0, layout);
            assert_eq!(gains.len(), ch);
            for (idx, &g) in gains.iter().enumerate() {
                let want = if has_lfe && idx == 3 { 0.0 } else { expected };
                assert!((g - want).abs() < 1e-5, "{layout:?} {idx}: {g} vs {want}");
            }
        }
    }

    let low = sine(60.0, 512, 0.5);
    let sp = Space {
        room: true,
        ..pos_space([0.0, 0.0, 1.0], 0.0)
    };
    assert!(surround::render(&[], RATE, 1.0, sp, Surround51)
        .1
        .is_empty());
    assert!(surround::render(&low, 0, 1.0, sp, Surround51).1.is_empty());

    let (ch, out) = surround::render(&low, RATE, 0.8, sp, Surround51);
    assert_eq!(ch, 6);
    let tail = &out[low.len() * 6..];
    assert!(channel_energy(tail, 6, 2) > 0.0);
    assert_eq!(channel_energy(tail, 6, 3), 0.0);

    let dirty = [0.1, f32::NAN, f32::INFINITY, -0.2];
    let (_, dirty_out) = surround::render(&dirty, RATE, 0.5, sp, Surround71);
    assert!(dirty_out.iter().all(|s| s.is_finite()));
}

#[test]
fn limiter_zero_channels_empty_partial_frame_and_release_recovery() {
    assert_eq!(Limiter::with_channels(std::iter::empty(), 0).next(), None);

    let zero_ch: Vec<f32> = Limiter::with_channels([2.0, -2.0, 0.1].into_iter(), 0).collect();
    assert_eq!(zero_ch.len(), 3);
    assert!(zero_ch
        .iter()
        .all(|s| s.is_finite() && s.abs() <= CEILING + 1e-5));

    let partial = [4.0, 2.0, -1.0, 0.5, f32::NAN];
    let p_out: Vec<f32> = Limiter::with_channels(partial.into_iter(), 3).collect();
    assert_eq!(p_out.len(), partial.len());
    assert!(p_out
        .iter()
        .all(|s| s.is_finite() && s.abs() <= CEILING + 1e-5));
    assert_eq!(p_out[4], 0.0);

    let mut samples = vec![5.0f32];
    samples.extend(std::iter::repeat_n(0.5f32, 10_000));
    let out: Vec<f32> = Limiter::with_channels(samples.clone().into_iter(), 1).collect();
    assert!(out[0].abs() <= CEILING + 1e-5);
    assert!(out[1] < 0.2);
    assert!(out[5_000] > out[1]);
    assert!(out[10_000] > out[5_000] && out[10_000] <= 0.5);

    let again: Vec<f32> = Limiter::with_channels(samples.into_iter(), 1).collect();
    assert_bits_eq(&out, &again);
}
