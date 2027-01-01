//! `mw-audio` 纯 CPU 接线集成测试：覆盖混音器、空间音乐、配乐状态机、脚步、号角、字幕、WAV 与确定性边界。

use mw_audio::synth::Clip;
use mw_audio::{
    attenuation, fine_surface_fallback_key, fine_surface_key, fine_surface_name_zh,
    subtitle_lang_key, Channel, Cue, HornCall, ListenerPose, Mixer, MusicEvent, MusicMood,
    MusicScheduler, Recorder, Sound, SoundDef, SoundRegistry, SoundTable, SpatialMode, Stepper,
    SubtitleBuffer, SubtitleDir, SubtitleEntry, Surface, Surroundings, DEFAULT_MUSIC_FADE_MS,
    FINE_SURFACES, MAX_MUSIC_GAP_MS,
};
use std::collections::BTreeSet;

fn table_with_variants() -> SoundTable {
    SoundTable::parse(
        "# 注释行应忽略\n\
         step.stone = stone_a.wav, stone_b.wav, ,\n\
         pack.custom = c1.wav, c2.wav\n\
         horn_call = horn_a.wav, horn_b.wav\n\
         empty.only = , ,\n\
         no_equals_line\n",
    )
}

#[test]
fn horn_calls_round_trip_and_attenuate_over_long_range() {
    let mut slugs = BTreeSet::new();
    for h in HornCall::ALL {
        assert!(slugs.insert(h.slug()));
        assert_eq!(HornCall::from_slug(h.slug()), Some(h));
        assert_eq!(h.key(), format!("horn_call.{}", h.slug()));
        assert_eq!(h.id(), format!("base:horn_call.{}", h.slug()));
        assert!(!h.name_zh().is_empty());
    }
    assert_eq!(HornCall::from_slug("missing_horn"), None);

    let mut reg = SoundRegistry::new();
    reg.register(SoundDef {
        id: HornCall::DawnCall.id(),
        channel: Channel::Ambient,
        cooldown_ms: 250,
        max_distance: Some(HornCall::MAX_DISTANCE),
        fallback_id: None,
    })
    .unwrap();
    let mut m = Mixer::new(table_with_variants());
    m.set_registry(reg);
    m.set_listener(Some([0.0, 0.0, 0.0]));

    let id = HornCall::DawnCall.id();
    let near = m.submit_def(&id, Some([0.0, 0.0, 0.0]), 1.0, 1.0).unwrap();
    m.tick(3_000);
    let mid = m
        .submit_def(&id, Some([128.0, 0.0, 0.0]), 1.0, 1.0)
        .unwrap();
    m.tick(3_000);
    assert!(m
        .submit_def(&id, Some([257.0, 0.0, 0.0]), 1.0, 1.0)
        .is_none());
    assert!((near.volume - 1.0).abs() < 1e-4 && (mid.volume - 0.5).abs() < 1e-4);
    assert_eq!(mid.pitch, 1.0);
    assert_eq!(
        attenuation(Some([256.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0]), Some(256.0)),
        0.0
    );
}

#[test]
fn submit_def_has_sound_and_emit_wiring() {
    let mut m = Mixer::new(table_with_variants());
    assert!(m.has_sound("step.stone") && m.has_sound("step.stone.extra"));
    assert!(!m.has_sound("empty.only") && !m.has_sound("unknown.sound"));
    assert!(m.submit_def("pack:unregistered", None, 1.0, 1.0).is_none());
    m.registry_mut()
        .register(SoundDef::new("base:pack.custom", Channel::Ambient))
        .unwrap();
    m.registry_mut()
        .register(SoundDef {
            id: "pack:custom_alias".into(),
            channel: Channel::Ambient,
            cooldown_ms: 40,
            max_distance: Some(10.0),
            fallback_id: Some("base:pack.custom".into()),
        })
        .unwrap();
    assert!(m.has_sound("pack:custom_alias"));

    let mut rec = Recorder::default();
    let pos = Some([0.0, 0.0, 0.0]);
    let p1 = m.submit_def("pack:custom_alias", pos, 1.0, 1.0).unwrap();
    assert_eq!(p1.channel, Channel::Ambient);
    assert!(p1.file.is_some());
    assert!(!m.emit_id(
        "pack:custom_alias",
        Channel::Ambient,
        None,
        1.0,
        1.0,
        &mut rec
    ));
    assert!(rec.played.is_empty());

    m.tick(40);
    let p2 = m.submit_def("pack:custom_alias", pos, 1.0, 1.0).unwrap();
    assert_ne!(p1.file, p2.file, "连续变体应避免重复同一文件");

    let mut rec2 = Recorder::default();
    assert!(m.emit(Cue::new(Sound::Click), &mut rec2));
    assert!(!m.emit(Cue::new(Sound::Click), &mut rec2));
    assert_eq!(rec2.played.len(), 1);
}

#[test]
fn spatial_music_applies_distance_pan_underwater_and_focus_mute() {
    let mut m = Mixer::new(SoundTable::default());
    m.set_listener(Some([10.0, 0.0, 10.0]));
    m.set_look(0.0, 0.0);
    m.set_channel(Channel::Music, 0.5);
    m.set_master(0.8);

    let (g_r, p_r, c_dry) = m.spatial_music([20.0, 0.0, 10.0], 20.0);
    assert!((g_r - 0.2).abs() < 1e-4 && p_r > 0.5 && c_dry.is_none());

    m.set_surroundings(Surroundings {
        underwater: true,
        sheltered: false,
    });
    let (g_w, p_w, c_wet) = m.spatial_music([0.0, 0.0, 10.0], 20.0);
    assert!((g_w - 0.2).abs() < 1e-4 && p_w < -0.5 && c_wet == Some(800.0));

    m.set_mute_unfocused(true);
    m.set_focused(false);
    assert_eq!(m.spatial_music([10.0, 0.0, 10.0], 20.0).0, 0.0);
    assert_eq!(m.effective_gain(Channel::Music), 0.0);
}

#[test]
fn music_scheduler_clamps_loops_cancels_fade_and_cycles_pitch() {
    let mut sched = MusicScheduler::new(MAX_MUSIC_GAP_MS + 50_000, 10);
    assert_eq!(sched.gap_ms(), MAX_MUSIC_GAP_MS);
    sched.set_gap_ms(u32::MAX);
    assert_eq!(sched.gap_ms(), MAX_MUSIC_GAP_MS);

    let mut looper = MusicScheduler::new(0, DEFAULT_MUSIC_FADE_MS);
    let mut pitches = Vec::new();
    for _ in 0..3 {
        match looper.tick(MusicMood::Boss.phrase_ms(), MusicMood::Boss) {
            Some(MusicEvent::Play { mood, pitch, .. }) => {
                assert_eq!(mood, MusicMood::Boss);
                pitches.push(pitch);
            }
            other => panic!("gap=0 应直接续播，实际：{other:?}"),
        }
    }
    assert!((pitches[0] - 1.0).abs() < 1e-5);
    assert!((pitches[1] - 0.943_874).abs() < 1e-5);
    assert!((pitches[2] - 1.059_463).abs() < 1e-5);

    let mut fade = MusicScheduler::new(10_000, 1_000);
    assert!(matches!(
        fade.tick(0, MusicMood::Day),
        Some(MusicEvent::Play { .. })
    ));
    assert!(fade.tick(1_500, MusicMood::Day).is_none() && fade.current_gain() > 0.9);
    assert!(fade.tick(200, MusicMood::Night).is_none());
    assert_eq!(fade.active_mood(), Some(MusicMood::Day));
    assert!(fade.tick(0, MusicMood::Day).is_none());
    assert_eq!(fade.active_mood(), Some(MusicMood::Day));
}

#[test]
fn stepper_handles_strides_volumes_alternation_and_non_finite_moves() {
    let mut s = Stepper::default();
    assert!(s
        .update(f32::NAN, true, false, false, Surface::Stone)
        .is_none());
    assert!(s
        .update(f32::INFINITY, true, false, false, Surface::Stone)
        .is_none());
    assert!(s.update(2.0, false, false, false, Surface::Stone).is_none());
    assert!(s.update(1.6, true, false, false, Surface::Wood).is_none());

    let c1 = s.update(0.2, true, false, false, Surface::Wood).unwrap();
    assert_eq!(c1.sound, Sound::Step(Surface::Wood));
    assert!((c1.volume - 0.55).abs() < 1e-5 && (c1.pitch - 1.0).abs() < 1e-5);

    let c2 = s.update(1.7, true, false, true, Surface::Grass).unwrap();
    assert!((c2.volume - 0.25).abs() < 1e-5 && (c2.pitch - 0.94).abs() < 1e-5);

    assert!(s.update(2.0, true, true, false, Surface::Metal).is_none());
    let c3 = s.update(0.3, true, true, false, Surface::Metal).unwrap();
    assert!((c3.volume - 0.8).abs() < 1e-5 && (c3.pitch - 1.0).abs() < 1e-5);
}

#[test]
fn mixer_is_deterministic_and_sanitizes_invalid_scalars() {
    let run = || {
        let mut m = Mixer::new(table_with_variants());
        m.set_listener(Some([0.0, 0.0, 0.0]));
        m.set_spatial_mode(SpatialMode::Binaural);
        m.set_master(f32::NAN);
        assert_eq!(m.master, 0.0);
        m.set_master(2.5);
        assert_eq!(m.master, 1.0);
        m.set_channel(Channel::Blocks, -0.5);
        assert_eq!(m.channel_volume(Channel::Blocks), 0.0);
        m.set_channel(Channel::Blocks, 0.9);
        assert!(m
            .submit(Cue::new(Sound::Break(Surface::Stone)).volume(f32::NAN))
            .is_none());
        let p = m
            .submit(
                Cue::new(Sound::Break(Surface::Stone))
                    .at([4.0, 0.0, 0.0])
                    .pitch(f32::NAN),
            )
            .unwrap();
        assert!(p.pitch.is_finite() && p.volume.is_finite());
        assert_eq!(p.space.mode, SpatialMode::Binaural);
        p
    };
    assert_eq!(run(), run());
    let bad = ListenerPose::from_basis([0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert_eq!(bad, ListenerPose::default());
}

#[test]
fn subtitle_wiring_filters_channels_handles_reduced_motion_and_lang_keys() {
    let mut m = Mixer::new(table_with_variants());
    m.set_listener(Some([0.0, 0.0, 0.0]));
    m.set_look(0.0, 0.0);
    let mut subs = SubtitleBuffer::default();

    let click = m.submit(Cue::new(Sound::Click)).unwrap();
    subs.push_play(&click, "点击".into());
    assert!(subs.entries().is_empty());

    let step = m
        .submit(Cue::new(Sound::Step(Surface::Stone)).at([5.0, 0.0, 0.0]))
        .unwrap();
    subs.push_play(&step, "脚步".into());
    assert_eq!(subs.entries().len(), 1);
    assert_eq!(subs.entries()[0].dir, SubtitleDir::Right);
    assert_eq!(subs.entries()[0].dir.format("脚步"), "脚步 >");

    subs.push_entry("custom:s".into(), "短字幕".into(), SubtitleDir::Left, 10);
    assert_eq!(subs.entries().back().unwrap().ttl_ms, 250);
    let e = SubtitleEntry {
        id: "t".into(),
        text: "x".into(),
        dir: SubtitleDir::Center,
        age_ms: 2_800,
        ttl_ms: 3_000,
    };
    assert!((e.alpha(false) - 0.4).abs() < 1e-4 && e.alpha(true) == 1.0);
    subs.clear();
    assert!(subs.entries().is_empty());

    assert_eq!(subtitle_lang_key("music.day"), None);
    assert_eq!(subtitle_lang_key("click.ok"), None);
    assert_eq!(subtitle_lang_key("unknown_sfx"), None);
    assert_eq!(
        subtitle_lang_key("horn_call.dawn_call").as_deref(),
        Some("subtitle.horn_call.dawn_call")
    );
    assert_eq!(
        subtitle_lang_key("machine.press").as_deref(),
        Some("subtitle.machine.press")
    );
}

#[test]
fn wav_stereo_downmix_padding_and_fine_surface_guards() {
    let mut wav = b"RIFF".to_vec();
    wav.extend_from_slice(&46u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEjunk\x03\x00\x00\x00abc0fmt "); // 含奇数长度块对齐字节
    wav.extend_from_slice(&[16, 0, 0, 0, 1, 0, 2, 0]);
    wav.extend_from_slice(&22_050u32.to_le_bytes());
    wav.extend_from_slice(&88_200u32.to_le_bytes());
    wav.extend_from_slice(&[4, 0, 16, 0]);
    wav.extend_from_slice(b"data\x04\x00\x00\x00");
    wav.extend_from_slice(&16_384i16.to_le_bytes());
    wav.extend_from_slice(&(-16_384i16).to_le_bytes());
    let clip = Clip::from_wav(&wav).unwrap();
    assert!(clip.rate == 22_050 && clip.samples.len() == 1 && clip.samples[0].abs() < 1e-6);

    for mat in FINE_SURFACES {
        assert!(
            !fine_surface_name_zh(mat).is_empty() && !fine_surface_fallback_key(mat).is_empty()
        );
    }
    assert_eq!(fine_surface_key("base:blue_ice"), Some("blue_ice"));
    assert_eq!(fine_surface_key("base:copper_block"), Some("copper"));
    assert_eq!(fine_surface_key("base:copper_ore"), None);
    assert_eq!(fine_surface_key("base:logic_device"), None);
    assert_eq!(fine_surface_key("base:sandstone"), None);
    assert_eq!(fine_surface_fallback_key("copper"), "metal");
    assert_eq!(fine_surface_fallback_key("ice"), "glass");
}
