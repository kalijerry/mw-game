//! 动态配乐调度、原创合成音景、细分冰晶/紫晶/铜块音色、8 种远程号角与无障碍字幕测试。

use mw_audio::{
    fine_surface_key, subtitle_lang_key, synth, Channel, HornCall, MusicEvent, MusicMood,
    MusicScheduler, Play, Space, SubtitleBuffer, SubtitleDir, DEFAULT_MUSIC_FADE_MS,
    MAX_MUSIC_GAP_MS, MAX_SUBTITLE_ENTRIES,
};

#[test]
fn music_mood_resolution_follows_priority_order() {
    assert_eq!(
        MusicMood::resolve(true, true, true, "cinder_rift", Some("tundra"), true),
        MusicMood::MainMenu
    );
    assert_eq!(
        MusicMood::resolve(false, true, true, "cinder_rift", Some("tundra"), true),
        MusicMood::Boss
    );
    assert_eq!(
        MusicMood::resolve(false, true, true, "cinder_rift", Some("tundra"), false),
        MusicMood::Underwater
    );
    assert_eq!(
        MusicMood::resolve(
            false,
            false,
            false,
            "base:cinder_rift",
            Some("meadow"),
            false
        ),
        MusicMood::CinderRift
    );
    assert_eq!(
        MusicMood::resolve(
            false,
            false,
            false,
            "base:end_sanctum",
            Some("meadow"),
            false
        ),
        MusicMood::EndRealm
    );
    assert_eq!(
        MusicMood::resolve(false, false, false, "base:main", Some("tundra"), false),
        MusicMood::Tundra
    );
    assert_eq!(
        MusicMood::resolve(false, false, false, "base:main", Some("red_sand"), false),
        MusicMood::Desert
    );
    assert_eq!(
        MusicMood::resolve(false, false, false, "base:main", Some("taiga"), false),
        MusicMood::Forest
    );
    assert_eq!(
        MusicMood::resolve(false, false, true, "base:main", Some("meadow"), false),
        MusicMood::Night
    );
    assert_eq!(
        MusicMood::resolve(false, false, false, "base:main", Some("meadow"), false),
        MusicMood::Day
    );
}

#[test]
fn music_scheduler_fades_switches_and_respects_silence_gap() {
    let mut sched = MusicScheduler::new(10_000, DEFAULT_MUSIC_FADE_MS);
    let first = sched.tick(16, MusicMood::Day);
    assert!(matches!(
        first,
        Some(MusicEvent::Play {
            mood: MusicMood::Day,
            ..
        })
    ));
    // 先推进至满音量，再切换情绪进入淡出，并在淡出结束时切入目标曲。
    assert!(sched.tick(2_500, MusicMood::Day).is_none());
    assert!((sched.current_gain() - 1.0).abs() < 1e-4);
    assert!(sched.tick(0, MusicMood::Boss).is_none());
    assert!(sched.tick(1_000, MusicMood::Boss).is_none());
    let gain_mid = sched.current_gain();
    assert!(gain_mid > 0.0 && gain_mid < 1.0);
    let switched = sched.tick(DEFAULT_MUSIC_FADE_MS, MusicMood::Boss);
    assert!(matches!(
        switched,
        Some(MusicEvent::Play {
            mood: MusicMood::Boss,
            ..
        })
    ));
    // 淡出中途切回原曲则取消切换。
    assert!(sched.tick(2_000, MusicMood::Boss).is_none());
    assert!(sched.tick(500, MusicMood::Night).is_none());
    assert!(sched.tick(100, MusicMood::Boss).is_none());
    assert_eq!(sched.active_mood(), Some(MusicMood::Boss));
    // 曲终进入静音间隔，且间隔受上限钳制。
    assert_eq!(
        sched.tick(MusicMood::Boss.phrase_ms(), MusicMood::Boss),
        Some(MusicEvent::EnterSilence)
    );
    assert!(sched.tick(5_000, MusicMood::Boss).is_none());
    assert!(matches!(
        sched.tick(6_000, MusicMood::Boss),
        Some(MusicEvent::Play {
            mood: MusicMood::Boss,
            ..
        })
    ));
    sched.set_gap_ms(u32::MAX);
    assert_eq!(sched.gap_ms(), MAX_MUSIC_GAP_MS);
}

#[test]
fn fine_surface_distinguishes_ice_variants_amethyst_and_copper_blocks() {
    assert_eq!(fine_surface_key("base:ice"), Some("ice"));
    assert_eq!(fine_surface_key("base:pack_ice"), Some("packed_ice"));
    assert_eq!(fine_surface_key("base:packed_ice"), Some("packed_ice"));
    assert_eq!(fine_surface_key("base:blue_ice"), Some("blue_ice"));
    assert_eq!(fine_surface_key("base:frosted_ice"), Some("frosted_ice"));
    assert_eq!(fine_surface_key("base:amethyst_cluster"), Some("amethyst"));
    assert_eq!(fine_surface_key("base:copper_block"), Some("copper"));
    assert_eq!(fine_surface_key("base:ore_copper"), None);
    assert_eq!(fine_surface_key("base:stone"), None);
    assert_eq!(fine_surface_key("base:device_hub"), None);
}

#[test]
fn all_new_music_ambient_materials_and_eight_horns_synthesize_cleanly() {
    let mut keys: Vec<String> = MusicMood::ALL.iter().map(|m| m.key().to_owned()).collect();
    keys.extend(
        [
            "ambient.cave_echo",
            "ambient.underwater",
            "ambient.desert_wind",
            "ambient.ice_creak",
            "ambient.ice_chime",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    assert_eq!(HornCall::ALL.len(), 8);
    for h in HornCall::ALL {
        assert_eq!(HornCall::from_slug(h.slug()), Some(h));
        keys.push(h.key());
    }
    for mat in [
        "ice",
        "packed_ice",
        "blue_ice",
        "frosted_ice",
        "amethyst",
        "copper",
    ] {
        for act in ["step", "dig", "break", "place"] {
            keys.push(format!("{act}.{mat}"));
        }
    }
    for key in keys {
        let clip = synth::placeholder(&key);
        assert!(!clip.samples.is_empty(), "{key} 为空");
        let peak = clip.samples.iter().fold(0.0f32, |m, &s| {
            assert!(s.is_finite() && s.abs() <= 1.0, "{key} 含非法采样 {s}");
            m.max(s.abs())
        });
        assert!(peak > 0.05, "{key} 音量过低: {peak}");
    }
}

#[test]
fn subtitle_direction_dedup_cap_and_expiry_work_safely() {
    let make = |id: &str, key: &str, ch: Channel, dir_x: f32, dist: f32, positioned: bool| Play {
        sound: None,
        id: id.into(),
        key: key.into(),
        channel: ch,
        file: None,
        at: positioned.then_some([f64::from(dir_x) * f64::from(dist), 0.0, 0.0]),
        volume: 0.8,
        pitch: 1.0,
        space: Space {
            positioned,
            dir: [dir_x, 0.0, 0.0],
            distance: dist,
            ..Space::default()
        },
    };
    assert_eq!(
        SubtitleDir::from_play(&make("a", "blast.near", Channel::Blocks, -0.9, 8.0, true)),
        SubtitleDir::Left
    );
    assert_eq!(
        SubtitleDir::from_play(&make("b", "blast.near", Channel::Blocks, 0.9, 8.0, true)),
        SubtitleDir::Right
    );
    assert_eq!(
        SubtitleDir::from_play(&make("c", "step.stone", Channel::Movement, 1.0, 0.5, true)),
        SubtitleDir::Center
    );
    assert_eq!(
        SubtitleDir::from_play(&make(
            "d",
            "blast.near",
            Channel::Blocks,
            f32::NAN,
            8.0,
            true
        )),
        SubtitleDir::Center
    );
    assert_eq!(SubtitleDir::Left.format("爆炸"), "< 爆炸");
    assert_eq!(SubtitleDir::Right.format("爆炸"), "爆炸 >");
    assert_eq!(subtitle_lang_key("music.day"), None);
    assert_eq!(subtitle_lang_key("click.tick"), None);
    assert_eq!(
        subtitle_lang_key("horn_call.dawn_call").as_deref(),
        Some("subtitle.horn_call.dawn_call")
    );

    let mut buf = SubtitleBuffer::default();
    buf.push_play(
        &make("base:click", "click", Channel::Ui, 0.0, 0.0, false),
        "点击".into(),
    );
    buf.push_play(
        &make(
            "base:music.day",
            "music.day",
            Channel::Music,
            0.0,
            0.0,
            false,
        ),
        "配乐".into(),
    );
    assert!(buf.entries().is_empty());

    for i in 0..(MAX_SUBTITLE_ENTRIES + 3) {
        let id = format!("base:s_{i}");
        buf.push_play(
            &make(&id, "blast.near", Channel::Blocks, 1.0, 5.0, true),
            format!("声{i}"),
        );
    }
    assert_eq!(buf.entries().len(), MAX_SUBTITLE_ENTRIES);
    // 去重刷新寿命
    buf.advance(2_000);
    buf.push_play(
        &make("base:s_8", "blast.near", Channel::Blocks, -1.0, 5.0, true),
        "声8".into(),
    );
    assert_eq!(buf.entries().back().unwrap().dir, SubtitleDir::Left);
    buf.advance(1_100);
    assert_eq!(buf.entries().len(), 1);
    assert_eq!(buf.entries()[0].id, "base:s_8");
    assert_eq!(buf.entries()[0].alpha(true), 1.0);
    buf.advance(2_000);
    assert!(buf.entries().is_empty());
}
