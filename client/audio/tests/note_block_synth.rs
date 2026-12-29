//! 音符盒原创程序合成音色测试：20 种乐器（含 4 档氧化铜号角）与 9 种生物头颅叫声。

use mw_audio::synth;
use mw_audio::synth_note::INSTRUMENT_KEYS;
use mw_audio::synth_note_mobs::MOB_VOICE_KEYS;
use mw_audio::{Channel, Mixer, Recorder, SoundDef, SoundTable, SpatialMode};

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

fn spectral_brightness(samples: &[f32]) -> f32 {
    let diff_sq: f32 = samples.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    let amp_sq: f32 = samples.iter().map(|s| s * s).sum();
    if amp_sq <= 1e-9 {
        0.0
    } else {
        (diff_sq / amp_sq).sqrt()
    }
}

#[test]
fn all_instruments_and_mob_voices_are_deterministic_non_silent_and_distinct() {
    let mut clips = Vec::new();
    for key in INSTRUMENT_KEYS.into_iter().chain(MOB_VOICE_KEYS) {
        let full = format!("note.{key}");
        let a = synth::placeholder(&full);
        let b = synth::placeholder(&full);
        assert_eq!(a, b, "{full} 合成须确定性");
        let p = peak(&a.samples);
        assert!(p > 0.1 && p < 0.95, "{full} 峰值异常：{p}");
        assert!(
            a.samples.iter().all(|v| v.is_finite()),
            "{full} 不得含 NaN/Inf"
        );
        clips.push((key, a.samples));
    }
    for i in 0..clips.len() {
        for j in (i + 1)..clips.len() {
            assert_ne!(
                clips[i].1, clips[j].1,
                "{} 与 {} 波形不应相同",
                clips[i].0, clips[j].0
            );
        }
    }
}

#[test]
fn four_copper_horn_oxidation_stages_darken_monotonically() {
    let brightness: Vec<f32> = (0..4)
        .map(|s| spectral_brightness(&synth::placeholder(&format!("note.copper_horn_{s}")).samples))
        .collect();
    assert!(
        brightness[0] > brightness[1]
            && brightness[1] > brightness[2]
            && brightness[2] > brightness[3],
        "氧化程度升高，铜号角高频亮度应单调下降：{brightness:?}"
    );
}

#[test]
fn mixer_preserves_exact_note_pitch_with_3d_binaural_attenuation() {
    let mut mixer = Mixer::new(SoundTable::default());
    let mut def = SoundDef::new("base:note.bell", Channel::Blocks);
    def.cooldown_ms = 10;
    def.max_distance = Some(48.0);
    mixer.registry_mut().register(def).unwrap();
    mixer.set_listener(Some([0.0, 64.0, 0.0]));
    mixer.set_look(0.0, 0.0);
    mixer.set_spatial_mode(SpatialMode::Binaural);

    let mut rec = Recorder::default();
    assert!(mixer.emit_id(
        "base:note.bell",
        Channel::Blocks,
        Some([12.0, 64.0, 0.0]),
        1.0,
        1.5,
        &mut rec,
    ));
    let near = rec.played[0].clone();
    assert!((near.pitch - 1.5).abs() < 1e-6, "音高不得被随机抖动");
    assert_eq!(near.space.mode, SpatialMode::Binaural);
    assert!(near.space.pan > 0.5, "右侧声源应右偏：{}", near.space.pan);

    mixer.tick(50);
    assert!(mixer.emit_id(
        "base:note.bell",
        Channel::Blocks,
        Some([36.0, 64.0, 0.0]),
        1.0,
        1.5,
        &mut rec,
    ));
    assert!(rec.played[1].volume < near.volume, "远处音量应衰减");
    assert!(
        !mixer.emit_id(
            "base:note.bell",
            Channel::Blocks,
            Some([60.0, 64.0, 0.0]),
            1.0,
            1.0,
            &mut rec,
        ),
        "超出听距应静音"
    );
}
