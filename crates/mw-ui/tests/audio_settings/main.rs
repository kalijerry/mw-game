//! 音频设置兼容性、增益计算与声音登记表测试。

use mw_ui::settings::audio::{
    AudioSettings, SoundChannel, SoundDef, SoundRegistry, SpatialAudioMode,
};
use mw_ui::settings::Settings;
use std::collections::BTreeSet;
mod settings_page_audio_tab_exposes_six_channels_and_mute_unfocused_ops;

fn sound(id: &str, channel: SoundChannel, fallback_id: Option<&str>) -> SoundDef {
    SoundDef {
        id: id.to_string(),
        channel,
        cooldown_ms: 80,
        max_distance: Some(16.0),
        fallback_id: fallback_id.map(str::to_string),
    }
}

#[test]
fn legacy_json_loads_with_default_audio_settings() {
    let settings = Settings::from_json(r#"{"master_volume": 0.5}"#).expect("旧设置应可读取");
    assert_eq!(settings.master_volume, 0.5);
    assert_eq!(settings.audio, AudioSettings::default());
    for ch in SoundChannel::ALL {
        assert_eq!(settings.audio.channel_volume(ch), 1.0);
        assert!(!ch.key().is_empty());
        assert!(!ch.label().is_empty());
    }
    assert!(!settings.audio.mute_unfocused);

    let json = settings.to_json();
    let round_trip = Settings::from_json(&json).expect("序列化结果应可回读");
    assert_eq!(round_trip, settings);
}

#[test]
fn clamps_out_of_range_and_nan_volumes() {
    let raw = AudioSettings {
        music: -0.2,
        ambient: 1.8,
        blocks: f32::NAN,
        movement: f32::INFINITY,
        creatures: f32::NEG_INFINITY,
        ui: 0.4,
        mute_unfocused: true,
        spatial_mode: SpatialAudioMode::Auto,
        muted_sounds: BTreeSet::new(),
        music_gap_secs: 999,
        subtitles: true,
    };
    let clamped = raw.clone().clamped();
    assert_eq!(clamped.music, 0.0);
    assert_eq!(clamped.ambient, 1.0);
    assert_eq!(clamped.blocks, 0.0);
    assert_eq!(clamped.movement, 1.0);
    assert_eq!(clamped.creatures, 0.0);
    assert_eq!(clamped.ui, 0.4);
    assert!(clamped.mute_unfocused);

    let mut via_settings = Settings {
        audio: raw,
        ..Settings::default()
    };
    via_settings = via_settings.clamped();
    assert_eq!(via_settings.audio, clamped);

    let mut setter = AudioSettings::default();
    setter.set_channel_volume(SoundChannel::Music, 2.5);
    setter.set_channel_volume(SoundChannel::Ui, f32::NAN);
    assert_eq!(setter.channel_volume(SoundChannel::Music), 1.0);
    assert_eq!(setter.channel_volume(SoundChannel::Ui), 0.0);
}

#[test]
fn effective_gain_respects_master_channel_and_focus() {
    let mut audio = AudioSettings::default();
    audio.set_channel_volume(SoundChannel::Blocks, 0.5);
    audio.mute_unfocused = true;

    assert!((audio.effective_gain(0.8, SoundChannel::Blocks, true) - 0.4).abs() < 1e-6);
    assert_eq!(audio.effective_gain(0.8, SoundChannel::Blocks, false), 0.0);
    assert_eq!(audio.effective_gain(f32::NAN, SoundChannel::Ui, true), 0.0);
    assert_eq!(audio.effective_gain(2.0, SoundChannel::Ui, true), 1.0);

    audio.mute_unfocused = false;
    assert!((audio.effective_gain(0.8, SoundChannel::Blocks, false) - 0.4).abs() < 1e-6);
}

#[test]
fn registry_accepts_pack_sounds_and_rejects_invalid_or_duplicate_ids() {
    let mut reg = SoundRegistry::new();
    assert!(reg.is_empty());

    reg.register(sound("base:step.stone", SoundChannel::Movement, None))
        .expect("合法基础音效应注册成功");
    reg.register(sound(
        "pack_alpha:machine/press.hit",
        SoundChannel::Blocks,
        Some("base:step.stone"),
    ))
    .expect("合法玩法包音效应注册成功");
    assert_eq!(reg.len(), 2);
    assert!(!reg.is_empty());
    assert!(reg.get("pack_alpha:machine/press.hit").is_some());
    assert!(reg.get("missing:sound").is_none());

    // 重复 ID
    assert!(reg
        .register(sound("base:step.stone", SoundChannel::Movement, None))
        .is_err());

    // 非法 ID
    for bad in [
        "",
        "step.stone",
        ":step",
        "base:",
        "base:a:b",
        "Base:step",
        "base:step stone",
        "base:a..b",
        "base:/step",
        "base:step/",
    ] {
        assert!(
            reg.register(sound(bad, SoundChannel::Ui, None)).is_err(),
            "应拒绝非法 ID: {bad}"
        );
    }

    // 自回退与非法回退 ID
    assert!(reg
        .register(sound("base:loop", SoundChannel::Ui, Some("base:loop")))
        .is_err());
    assert!(reg
        .register(sound(
            "base:bad_fb",
            SoundChannel::Ui,
            Some("not-namespaced")
        ))
        .is_err());

    // 非法最大距离
    let mut neg = sound("base:neg", SoundChannel::Ambient, None);
    neg.max_distance = Some(-1.0);
    assert!(reg.register(neg).is_err());

    let mut nan = sound("base:nan", SoundChannel::Ambient, None);
    nan.max_distance = Some(f32::NAN);
    assert!(reg.register(nan).is_err());
}

#[test]
fn resolve_chain_follows_fallbacks_and_breaks_cycles() {
    let mut reg = SoundRegistry::new();
    reg.register(sound("base:step", SoundChannel::Movement, None))
        .unwrap();
    reg.register(sound(
        "pack:step.iron",
        SoundChannel::Movement,
        Some("base:step"),
    ))
    .unwrap();
    reg.register(sound(
        "pack:step.alloy",
        SoundChannel::Movement,
        Some("pack:step.iron"),
    ))
    .unwrap();

    let ids: Vec<&str> = reg
        .resolve_chain("pack:step.alloy")
        .into_iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(ids, vec!["pack:step.alloy", "pack:step.iron", "base:step"]);

    // 环回回退：a -> b -> a
    reg.register(sound("cycle:a", SoundChannel::Ui, Some("cycle:b")))
        .unwrap();
    reg.register(sound("cycle:b", SoundChannel::Ui, Some("cycle:a")))
        .unwrap();
    let cycle_ids: Vec<&str> = reg
        .resolve_chain("cycle:a")
        .into_iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(cycle_ids, vec!["cycle:a", "cycle:b"]);

    // 指向未注册回退时停在已存在的最后一个定义
    reg.register(sound("orphan:a", SoundChannel::Ui, Some("orphan:missing")))
        .unwrap();
    let orphan_ids: Vec<&str> = reg
        .resolve_chain("orphan:a")
        .into_iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(orphan_ids, vec!["orphan:a"]);
    assert!(reg.resolve_chain("unknown:x").is_empty());
}

#[test]
fn muted_sounds_defaults_empty_clamps_and_round_trips() {
    let legacy = Settings::from_json(r#"{"audio": {"music": 0.6}}"#).expect("旧设置应可读取");
    assert!(legacy.audio.muted_sounds.is_empty());
    assert!((legacy.audio.music - 0.6).abs() < 1e-6);

    let mut s = Settings::default();
    s.audio.muted_sounds.insert("  base:step.stone  ".into());
    s.audio.muted_sounds.insert("   ".into());
    s.audio.set_sound_muted("base:rain", true);
    s.audio.set_sound_muted("  ", true);
    let clamped = s.clamped();
    assert!(clamped.audio.is_sound_muted("base:step.stone"));
    assert!(clamped.audio.is_sound_muted("base:rain"));
    assert_eq!(clamped.audio.muted_sounds.len(), 2);

    let round = Settings::from_json(&clamped.to_json()).expect("序列化后应可回读");
    assert_eq!(round.audio.muted_sounds, clamped.audio.muted_sounds);

    let mut cleared = round;
    cleared.audio.set_sound_muted("base:step.stone", false);
    assert!(!cleared.audio.is_sound_muted("base:step.stone"));
    assert!(cleared.audio.is_sound_muted("base:rain"));
    cleared.audio.clear_muted_sounds();
    assert!(cleared.audio.muted_sounds.is_empty());
}
