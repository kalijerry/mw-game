//! 15 张原创可收集音乐唱片的纯 Rust 程序化编曲与合成器。
//!
//! 零外部录音、零第三方素材与链接；每张唱片按固定种子、调式、速度、和弦进行与主旋律动机
//! 确定性合成单声道 PCM（22050 Hz），时长与 `mw-mod-containers::jukebox::DISCS` 一一对应。

mod scores;

use self::scores::{Timbre, TrackScore, TRACKS};
use crate::synth::{Clip, RATE};
use crate::synth_dsp::{finish, Biquad, Rng};
use std::f32::consts::TAU;

/// 返回曲目编号（1..=15）对应的合成时长（毫秒）。
pub fn track_duration_ms(track: u8) -> Option<u32> {
    let idx = usize::from(track.checked_sub(1)?);
    TRACKS.get(idx).map(|t| t.duration_ms)
}

fn note_hz(score: &TrackScore, degree: usize, octave_shift: i32) -> f32 {
    let semi = i32::from(score.scale[degree % score.scale.len()]) + 12 * octave_shift;
    score.root_hz * (semi as f32 / 12.0).exp2()
}

fn add_voice(out: &mut [f32], start: usize, secs: f32, freq: f32, gain: f32, timbre: Timbre) {
    let len = ((secs * RATE as f32) as usize).max(1);
    let end = (start + len).min(out.len());
    let mut phase = 0.0f32;
    let inv_rate = 1.0 / RATE as f32;
    for (i, sample) in out[start..end].iter_mut().enumerate() {
        let t = i as f32 * inv_rate;
        let u = i as f32 / len as f32;
        phase += TAU * freq * inv_rate;
        let (sig, env) = match timbre {
            Timbre::Keys => {
                let s = phase.sin()
                    + 0.35 * (2.0 * phase).sin() * (-t * 2.5).exp()
                    + 0.12 * (3.0 * phase).sin() * (-t * 4.0).exp();
                let e = (t * 80.0).min(1.0) * (-t * 2.2).exp() * (1.0 - u).min(1.0);
                (s, e)
            }
            Timbre::Bell => {
                let s = phase.sin()
                    + 0.42 * (2.0 * phase).sin() * (-t * 1.8).exp()
                    + 0.2 * (3.01 * phase).sin() * (-t * 3.1).exp();
                let e = (t * 160.0).min(1.0) * (-t * 1.6).exp();
                (s, e)
            }
            Timbre::Pluck => {
                let s = phase.sin()
                    + 0.5 * (2.0 * phase).sin() * (-t * 6.0).exp()
                    + 0.28 * (3.0 * phase).sin() * (-t * 9.0).exp();
                let e = (t * 220.0).min(1.0) * (-t * 4.2).exp();
                (s, e)
            }
            Timbre::Flute => {
                let vib = 1.0 + 0.004 * (TAU * 5.2 * t).sin();
                let p = phase * vib;
                let s = p.sin() + 0.18 * (2.0 * p).sin() + 0.06 * (3.0 * p).sin();
                let e = (u * 8.0).min(1.0) * ((1.0 - u) * 5.0).min(1.0);
                (s, e)
            }
            Timbre::Organ => {
                let s = phase.sin() + 0.45 * (2.0 * phase).sin() + 0.25 * (0.5 * phase).sin();
                let e = (u * 12.0).min(1.0) * ((1.0 - u) * 8.0).min(1.0);
                (s, e)
            }
        };
        *sample += sig * env * gain;
    }
}

fn add_echo(buf: &mut [f32], delay_s: f32, feedback: f32) {
    let delay = ((delay_s * RATE as f32) as usize).max(1);
    for i in delay..buf.len() {
        buf[i] += buf[i - delay] * feedback;
    }
}

/// 按曲目编号（1..=15）确定性合成一段完整的原创音乐唱片音频。
pub fn music_track(track: u8) -> Clip {
    let idx = usize::from(track.saturating_sub(1)).min(TRACKS.len() - 1);
    let score = &TRACKS[idx];
    let total = (score.duration_ms as u64 * u64::from(RATE) / 1000) as usize;
    let mut out = vec![0.0f32; total];
    let mut rng = Rng::new(score.seed);

    // 预生成 4 拍动机 A / B，形成 A-A'-B-A'' 乐句结构。
    let motif_a: [usize; 8] = std::array::from_fn(|_| (rng.next_u32() as usize) % 6);
    let motif_b: [usize; 8] = std::array::from_fn(|_| (rng.next_u32() as usize) % 6);

    let beat_s = 60.0 / score.bpm;
    let bar_s = beat_s * 4.0;
    let bar_n = (bar_s * RATE as f32) as usize;
    let beat_n = (beat_s * RATE as f32).max(1.0) as usize;
    let eighth_n = (beat_n / 2).max(1);

    let mut bar = 0usize;
    while bar * bar_n < total {
        let base = bar * bar_n;
        let chord_deg = usize::from(score.chords[bar % score.chords.len()]);
        // 和弦铺底（三和弦）。
        for (offset_deg, gain) in [(0, 0.14), (2, 0.11), (4, 0.10)] {
            let f = note_hz(score, chord_deg + offset_deg, -1);
            add_voice(&mut out, base, bar_s * 0.96, f, gain, Timbre::Organ);
        }
        // 低音根音与五音律动。
        let bass_root = note_hz(score, chord_deg, -2);
        let bass_fifth = note_hz(score, chord_deg + 4, -2);
        add_voice(&mut out, base, beat_s * 1.8, bass_root, 0.24, Timbre::Keys);
        let mid = base + beat_n * 2;
        if mid < total {
            add_voice(&mut out, mid, beat_s * 1.8, bass_fifth, 0.20, Timbre::Keys);
        }
        // 轻柔分解和弦（八分音符）。
        for step in 0..8 {
            let pos = base + step * eighth_n;
            if pos >= total {
                break;
            }
            let arp_deg = chord_deg + [0, 2, 4, 2][step % 4];
            let f = note_hz(score, arp_deg, 0);
            add_voice(&mut out, pos, beat_s * 0.65, f, 0.08, score.timbre);
        }
        // 主旋律动机（A - A' - B - A''）。
        let phrase = bar % 4;
        let motif = if phrase == 2 { &motif_b } else { &motif_a };
        for (step, &deg) in motif.iter().enumerate() {
            let rest = (step + bar) % 5 == 4;
            if rest {
                continue;
            }
            let pos = base + step * eighth_n;
            if pos >= total {
                break;
            }
            let oct = if phrase == 1 && step >= 4 { 2 } else { 1 };
            let lift = if phrase == 3 && step == 7 { 2 } else { 0 };
            let f = note_hz(score, deg + lift, oct);
            let dur = if step % 2 == 0 {
                beat_s * 0.95
            } else {
                beat_s * 0.52
            };
            add_voice(&mut out, pos, dur, f, 0.22, score.timbre);
        }
        bar += 1;
    }

    if score.pulse_echo {
        add_echo(&mut out, beat_s * 0.75, 0.28);
    }
    let mut lp = Biquad::lowpass(score.cutoff_hz, 0.72);
    for s in &mut out {
        *s = lp.step(*s);
    }
    finish(&mut out, 0.30, 0.85, 0.62);
    Clip {
        rate: RATE,
        samples: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fifteen_tracks_synthesize_deterministically_with_exact_lengths() {
        let mut heads = std::collections::BTreeSet::new();
        for track in 1..=15u8 {
            let dur = track_duration_ms(track).unwrap();
            let clip = music_track(track);
            let expected_len = (dur as u64 * u64::from(RATE) / 1000) as usize;
            assert_eq!(clip.samples.len(), expected_len, "track {track}");
            let peak = clip.samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.2 && peak < 0.72, "track {track} peak {peak}");
            assert!(clip.samples.iter().all(|v| v.is_finite()), "track {track}");
            let sig: Vec<i32> = clip.samples[RATE as usize..RATE as usize + 8]
                .iter()
                .map(|v| (v * 1000.0) as i32)
                .collect();
            assert!(heads.insert(sig), "track {track} collided");
        }
        assert_eq!(music_track(1), music_track(1));
        assert_eq!(track_duration_ms(0), None);
        assert_eq!(track_duration_ms(16), None);
    }
}
