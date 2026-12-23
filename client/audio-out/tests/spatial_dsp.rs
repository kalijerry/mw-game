//! 全景声 DSP 集成测试：扬声器布局检测、双耳三维渲染、4.0/5.1/7.1 环绕解码与帧同步限幅。

use mw_audio::{Space, SpatialMode};
use mw_audio_out::{binaural, dsp, limiter::Limiter, surround, SpeakerLayout};

const RATE: u32 = 44_100;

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

fn peak_frame(interleaved: &[f32], channels: usize, ch: usize) -> usize {
    interleaved
        .chunks_exact(channels)
        .enumerate()
        .max_by(|(_, a), (_, b)| a[ch].abs().total_cmp(&b[ch].abs()))
        .map(|(idx, _)| idx)
        .unwrap_or(0)
}

fn space_at(dir: [f32; 3], spread: f32) -> Space {
    Space {
        positioned: true,
        dir,
        distance: if spread > 0.5 { 0.2 } else { 6.0 },
        spread,
        ..Space::default()
    }
}

#[test]
fn layout_detection_and_mode_resolution() {
    use SpeakerLayout::*;
    let cases = [
        (0, Stereo),
        (1, Mono),
        (2, Stereo),
        (3, Stereo),
        (4, Quad),
        (5, Quad),
        (6, Surround51),
        (7, Surround51),
        (8, Surround71),
        (12, Surround71),
    ];
    for (count, expected) in cases {
        assert_eq!(SpeakerLayout::from_channel_count(count), expected);
    }
    assert_eq!(Mono.channel_count(), 1);
    assert_eq!(Stereo.channel_count(), 2);
    assert_eq!(Quad.channel_count(), 4);
    assert_eq!(Surround51.channel_count(), 6);
    assert_eq!(Surround71.channel_count(), 8);

    assert_eq!(
        Stereo.resolve_mode(SpatialMode::Auto),
        SpatialMode::Binaural
    );
    assert_eq!(Mono.resolve_mode(SpatialMode::Auto), SpatialMode::Binaural);
    for layout in [Quad, Surround51, Surround71] {
        assert_eq!(
            layout.resolve_mode(SpatialMode::Auto),
            SpatialMode::Surround
        );
    }
    assert_eq!(
        Surround51.resolve_mode(SpatialMode::Binaural),
        SpatialMode::Binaural
    );
    assert_eq!(
        Stereo.resolve_mode(SpatialMode::Stereo),
        SpatialMode::Stereo
    );
}

#[test]
fn binaural_itd_sign_symmetry_and_near_field_spread() {
    let mut impulse = vec![0.0f32; 256];
    impulse[16] = 1.0;

    let right_out = binaural::render(&impulse, RATE, 1.0, space_at([1.0, 0.0, 0.0], 0.0));
    let (pl, pr) = (peak_frame(&right_out, 2, 0), peak_frame(&right_out, 2, 1));
    assert_eq!(pr, 16);
    assert!(pl > pr + 20 && pl < pr + 36, "left delay={}", pl - pr);

    let left_out = binaural::render(&impulse, RATE, 1.0, space_at([-1.0, 0.0, 0.0], 0.0));
    let (pl2, pr2) = (peak_frame(&left_out, 2, 0), peak_frame(&left_out, 2, 1));
    assert_eq!(pl2, 16);
    assert!(
        pr2 > pl2 + 20 && pr2 < pl2 + 36,
        "right delay={}",
        pr2 - pl2
    );

    for sp in [
        space_at([0.0, 0.0, 1.0], 0.0),
        space_at([1.0, 0.0, 0.0], 1.0),
    ] {
        let out = binaural::render(&impulse, RATE, 1.0, sp);
        assert!(out.chunks_exact(2).all(|f| f[0] == f[1]));
    }
}

#[test]
fn binaural_ild_head_shadow_and_spectral_cues() {
    let tone = sine(6_000.0, 4_410, 0.5);
    let right_out = binaural::render(&tone, RATE, 1.0, space_at([1.0, 0.0, 0.0], 0.0));
    let (er_l, er_r) = (
        channel_energy(&right_out, 2, 0),
        channel_energy(&right_out, 2, 1),
    );
    assert!(er_r > er_l * 3.0, "er_r={er_r}, er_l={er_l}");

    let front = binaural::render(&tone, RATE, 1.0, space_at([0.0, 0.0, 1.0], 0.0));
    let back = binaural::render(&tone, RATE, 1.0, space_at([0.0, 0.0, -1.0], 0.0));
    assert!(channel_energy(&front, 2, 0) > channel_energy(&back, 2, 0) * 1.5);

    let above = binaural::render(&tone, RATE, 1.0, space_at([0.0, 1.0, 0.0], 0.0));
    let below = binaural::render(&tone, RATE, 1.0, space_at([0.0, -1.0, 0.0], 0.0));
    assert!(channel_energy(&above, 2, 0) > channel_energy(&below, 2, 0) * 1.4);
}

#[test]
fn binaural_reverb_is_decorrelated_and_nan_safe() {
    let burst = vec![0.5f32; 256];
    let space = Space {
        positioned: true,
        dir: [0.0, 0.0, 1.0],
        reverb_mix: 0.5,
        ..Space::default()
    };
    let wet = binaural::render(&burst, RATE, 1.0, space);
    let tail = &wet[burst.len() * 2..];
    assert!(channel_energy(tail, 2, 0) > 0.0 && channel_energy(tail, 2, 1) > 0.0);
    let diff: f32 = tail.chunks_exact(2).map(|f| (f[0] - f[1]).abs()).sum();
    assert!(diff > 1e-2, "L/R reverb tails must be decorrelated");

    let bad = Space {
        positioned: true,
        dir: [f32::NAN, f32::INFINITY, -1.0],
        spread: f32::NAN,
        ..Space::default()
    };
    let safe = binaural::render(&burst, RATE, 0.5, bad);
    assert!(safe.iter().all(|s| s.is_finite()));
    assert!(safe.chunks_exact(2).all(|f| f[0] == f[1]));
}

#[test]
fn surround_constant_power_routing_and_spread() {
    use SpeakerLayout::*;
    for layout in [Quad, Surround51, Surround71] {
        for deg in (0..360).step_by(15) {
            let rad = (deg as f32).to_radians();
            let gains = surround::speaker_gains([rad.sin(), 0.0, rad.cos()], 0.0, layout);
            let power: f32 = gains.iter().map(|x| x * x).sum();
            assert!(
                (power - 1.0).abs() < 1e-4,
                "{layout:?} deg={deg} power={power}"
            );
            if matches!(layout, Surround51 | Surround71) {
                assert_eq!(gains[3], 0.0);
            }
        }
    }

    let g_fc = surround::speaker_gains([0.0, 0.0, 1.0], 0.0, Surround51);
    assert!((g_fc[2] - 1.0).abs() < 1e-4);
    let fr_rad = 30.0f32.to_radians();
    let g_fr = surround::speaker_gains([fr_rad.sin(), 0.0, fr_rad.cos()], 0.0, Surround51);
    assert!((g_fr[1] - 1.0).abs() < 1e-4);
    let g_rear = surround::speaker_gains([0.0, 0.0, -1.0], 0.0, Surround51);
    assert!(g_rear[4] > 0.65 && g_rear[5] > 0.65);

    let g_sr = surround::speaker_gains([1.0, 0.0, 0.0], 0.0, Surround71);
    let g_sl = surround::speaker_gains([-1.0, 0.0, 0.0], 0.0, Surround71);
    assert!((g_sr[7] - 1.0).abs() < 1e-4 && (g_sl[6] - 1.0).abs() < 1e-4);

    let expected = (1.0f32 / 5.0).sqrt();
    for gains in [
        surround::speaker_gains([1.0, 0.0, 0.0], 1.0, Surround51),
        surround::speaker_gains([0.0, 1.0, 0.0], 0.0, Surround51),
    ] {
        for (idx, &val) in gains.iter().enumerate() {
            assert!((val - if idx == 3 { 0.0 } else { expected }).abs() < 1e-4);
        }
    }
}

#[test]
fn surround_lfe_low_pass_isolation_and_fallback() {
    let low = sine(60.0, 4_410, 0.6);
    let high = sine(5_000.0, 4_410, 0.6);
    let space = Space {
        mode: SpatialMode::Surround,
        reverb_mix: 0.4,
        ..space_at([0.5, 0.0, 0.866], 0.0)
    };
    for layout in [SpeakerLayout::Surround51, SpeakerLayout::Surround71] {
        let (ch_l, out_low) = dsp::render_for_layout(&low, RATE, 1.0, space, layout);
        let (ch_h, out_high) = dsp::render_for_layout(&high, RATE, 1.0, space, layout);
        assert_eq!(ch_l, layout.channel_count());
        assert_eq!(ch_h, layout.channel_count());
        let lfe_low = channel_energy(&out_low, ch_l as usize, 3);
        let lfe_high = channel_energy(&out_high, ch_h as usize, 3);
        assert!(lfe_low > 1.0 && lfe_high < lfe_low * 0.01);
    }

    for layout in [SpeakerLayout::Stereo, SpeakerLayout::Mono] {
        let (ch, out) = dsp::render_for_layout(&high, RATE, 0.7, space, layout);
        assert_eq!(ch, layout.channel_count());
        assert!(!out.is_empty() && out.iter().all(|s| s.is_finite()));
    }
}

#[test]
fn stereo_mode_air_absorption_and_mono_downmix() {
    let tone = sine(8_000.0, 4_410, 0.5);
    let classic = Space {
        mode: SpatialMode::Stereo,
        pan: 0.0,
        ..Space::default()
    };
    let (ch, out) = dsp::render_for_layout(&tone, RATE, 0.5, classic, SpeakerLayout::Stereo);
    assert_eq!(ch, 2);
    for (frame, &src) in out.chunks_exact(2).zip(&tone) {
        assert!((frame[0] - src * 0.5).abs() < 1e-4 && (frame[1] - src * 0.5).abs() < 1e-4);
    }

    let base = Space {
        mode: SpatialMode::Binaural,
        ..space_at([0.0, 0.0, 1.0], 0.0)
    };
    let far = Space {
        air_absorption_hz: Some(2_400.0),
        ..base
    };
    let (_, dry_out) = dsp::render_for_layout(&tone, RATE, 1.0, base, SpeakerLayout::Stereo);
    let (_, far_out) = dsp::render_for_layout(&tone, RATE, 1.0, far, SpeakerLayout::Stereo);
    assert!(channel_energy(&far_out, 2, 0) < channel_energy(&dry_out, 2, 0) * 0.25);

    let (mono_ch, mono_out) = dsp::render_for_layout(
        &tone,
        RATE,
        1.0,
        Space {
            mode: SpatialMode::Stereo,
            pan: 1.0,
            ..Space::default()
        },
        SpeakerLayout::Mono,
    );
    assert_eq!(mono_ch, 1);
    assert!(channel_energy(&mono_out, 1, 0) > 10.0);
}

#[test]
fn frame_linked_limiter_preserves_image_and_never_clips() {
    let stereo_frames: Vec<[f32; 2]> = vec![[4.0, 2.0], [1.0, -0.5], [0.2, 0.1]];
    let flat2: Vec<f32> = stereo_frames.iter().flatten().copied().collect();
    let out2: Vec<f32> = Limiter::with_channels(flat2.into_iter(), 2).collect();
    for (o, i) in out2.chunks_exact(2).zip(&stereo_frames) {
        assert!(o[0].abs() <= 0.95 + 1e-4 && o[1].abs() <= 0.95 + 1e-4);
        assert!(((o[1] / o[0]) - (i[1] / i[0])).abs() < 1e-5);
    }

    let frame6 = [6.0f32, 3.0, 1.5, 0.6, -2.4, 0.0];
    let mut flat6 = frame6.to_vec();
    flat6.extend_from_slice(&[f32::NAN, f32::INFINITY, 10.0, -5.0, 2.5, 1.0]);
    let out6: Vec<f32> = Limiter::with_channels(flat6.into_iter(), 6).collect();
    assert!(out6.iter().all(|s| s.is_finite() && s.abs() <= 0.95 + 1e-4));
    let gain = out6[0] / frame6[0];
    for ch in 0..6 {
        assert!((out6[ch] - frame6[ch] * gain).abs() < 1e-5);
    }
}
