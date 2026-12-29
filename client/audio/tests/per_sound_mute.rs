//! 单独静音、最近听到记录、试听接口与内置声音清单完整性测试。

use mw_audio::{
    all_sounds, is_valid_sound_id, Channel, Cue, MachineNoise, Mixer, PreviewBlocked, Recorder,
    Sound, SoundTable, Surface, MAX_RECENT_SOUNDS,
};
use std::collections::{BTreeMap, BTreeSet};

fn parse_enum_variants(source: &str, enum_name: &str) -> Vec<String> {
    let marker = format!("pub enum {enum_name} {{");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("找不到 {marker}"))
        + marker.len();
    let body = source[start..].split('}').next().expect("枚举缺少右花括号");
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .map(|line| {
            line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or("")
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn parse_lang_map(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (k, v) = line.split_once('=')?;
            Some((k.trim().to_owned(), v.trim().to_owned()))
        })
        .collect()
}

fn load_lang_map(lang_dir: &std::path::Path, locale: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let main_file = lang_dir.join(format!("{locale}.txt"));
    if main_file.is_file() {
        map.extend(parse_lang_map(&std::fs::read_to_string(main_file).unwrap()));
    }
    let topic_dir = lang_dir.join(locale);
    if let Ok(entries) = std::fs::read_dir(topic_dir) {
        let mut files: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("txt"))
            .collect();
        files.sort();
        for path in files {
            map.extend(parse_lang_map(&std::fs::read_to_string(path).unwrap()));
        }
    }
    map
}

fn sound_variant_name(sound: Sound) -> &'static str {
    match sound {
        Sound::Step(_) => "Step",
        Sound::Dig(_) => "Dig",
        Sound::Break(_) => "Break",
        Sound::Place(_) => "Place",
        Sound::Land => "Land",
        Sound::Splash => "Splash",
        Sound::SplashOut => "SplashOut",
        Sound::Swim => "Swim",
        Sound::Hurt => "Hurt",
        Sound::Drown => "Drown",
        Sound::Death => "Death",
        Sound::Eat => "Eat",
        Sound::Click => "Click",
        Sound::ClickBack => "ClickBack",
        Sound::ClickTab => "ClickTab",
        Sound::ClickToggle => "ClickToggle",
        Sound::ClickDenied => "ClickDenied",
        Sound::ClickTick => "ClickTick",
        Sound::Rain => "Rain",
        Sound::Thunder => "Thunder",
        Sound::Horn => "Horn",
        Sound::Bell => "Bell",
        Sound::Turbine => "Turbine",
        Sound::Machine(_) => "Machine",
        Sound::Blast => "Blast",
        Sound::BlastFar => "BlastFar",
    }
}

#[test]
fn all_sounds_covers_every_variant_with_unique_ids_and_names() {
    let cue_src = include_str!("../src/cue.rs");
    let machine_src = include_str!("../src/cue/machine.rs");
    let expected_surfaces = parse_enum_variants(cue_src, "Surface");
    let expected_machines = parse_enum_variants(machine_src, "MachineNoise");
    let expected_sounds = parse_enum_variants(cue_src, "Sound");

    assert_eq!(Surface::ALL.len(), expected_surfaces.len());
    assert_eq!(MachineNoise::ALL.len(), expected_machines.len());

    let listed_variants: BTreeSet<&str> =
        Sound::all().into_iter().map(sound_variant_name).collect();
    for name in &expected_sounds {
        assert!(
            listed_variants.contains(name.as_str()),
            "Sound::{name} 漏登记到 Sound::all()"
        );
    }

    let catalog = all_sounds();
    let expected_total =
        (expected_sounds.len() - 5) + 4 * expected_surfaces.len() + expected_machines.len();
    assert_eq!(catalog.len(), expected_total);

    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default/lang");
    let zh = load_lang_map(&root, "zh_cn");
    let en = load_lang_map(&root, "en_us");

    let mut seen = BTreeSet::new();
    for info in &catalog {
        assert!(is_valid_sound_id(&info.id), "非法声音 ID：{}", info.id);
        assert!(seen.insert(&info.id), "重复声音 ID：{}", info.id);
        assert!(!info.name.trim().is_empty(), "缺少中文名：{}", info.id);
        assert_ne!(info.name, info.id, "中文名不能直接用 ID：{}", info.id);
        assert_ne!(info.name, info.key, "中文名不能直接用键名：{}", info.id);
        assert_eq!(
            Sound::from_id(&info.id).map(Sound::id).as_deref(),
            Some(info.id.as_str())
        );

        let lang_key = format!("sound.name.{}", info.key);
        assert_eq!(
            zh.get(&lang_key).map(String::as_str),
            Some(info.name.as_str()),
            "zh_cn.txt 缺少或不一致：{lang_key}"
        );
        assert!(
            en.get(&lang_key).is_some_and(|v| !v.is_empty()),
            "en_us.txt 缺少英文名：{lang_key}"
        );
    }
    let stone_step = catalog.iter().find(|i| i.id == "base:step.stone").unwrap();
    assert_eq!(stone_step.name, "脚步（石头）");
}

#[test]
fn muting_stone_step_silences_only_stone_and_spares_cooldown_and_voices() {
    let mut mixer = Mixer::new(SoundTable::default());
    mixer.set_sound_muted("base:step.stone", true);

    assert!(mixer
        .submit(Cue::new(Sound::Step(Surface::Stone)))
        .is_none());
    let dirt = mixer.submit(Cue::new(Sound::Step(Surface::Dirt)));
    assert_eq!(dirt.map(|p| p.id).as_deref(), Some("base:step.dirt"));

    // 多次提交静音脚步不占发声名额，也不阻挡随后同族的脚步声。
    for _ in 0..20 {
        assert!(mixer
            .submit(Cue::new(Sound::Step(Surface::Stone)))
            .is_none());
    }
    for _ in 0..3 {
        mixer.tick(100);
        assert!(mixer.submit(Cue::new(Sound::Step(Surface::Dirt))).is_some());
    }

    // 解除静音后立刻可播，不受刚才静音提交的冷却影响。
    mixer.set_sound_muted("base:step.stone", false);
    assert!(mixer
        .submit(Cue::new(Sound::Step(Surface::Stone)))
        .is_some());
}

#[test]
fn continuous_rain_turbine_and_machine_stop_when_muted() {
    let mut mixer = Mixer::new(SoundTable::default());
    for (sound, id) in [
        (Sound::Rain, "base:rain"),
        (Sound::Turbine, "base:turbine"),
        (Sound::Machine(MachineNoise::Press), "base:machine.press"),
    ] {
        assert!(mixer.submit(Cue::new(sound)).is_some());
        mixer.set_sound_muted(id, true);
        for _ in 0..5 {
            mixer.tick(3_000);
            assert!(
                mixer.submit(Cue::new(sound)).is_none(),
                "{id} 静音后不应再续播"
            );
        }
        mixer.set_sound_muted(id, false);
        mixer.tick(3_000);
        assert!(
            mixer.submit(Cue::new(sound)).is_some(),
            "{id} 恢复后应可续播"
        );
    }
}

#[test]
fn recent_sounds_records_muted_and_custom_ids_most_recent_first_and_caps() {
    let mut mixer = Mixer::new(SoundTable::default());
    let mut rev = mixer.recent_rev();
    assert!(mixer
        .submit(Cue::new(Sound::Step(Surface::Stone)))
        .is_some());
    assert!(mixer.recent_rev() > rev);
    rev = mixer.recent_rev();

    assert!(mixer.submit(Cue::new(Sound::Rain)).is_some());
    mixer.set_sound_muted("base:bell", true);
    assert!(mixer.submit(Cue::new(Sound::Bell)).is_none());
    assert!(mixer
        .submit_id("pack:drill.loop", Channel::Blocks, None, 1.0, 1.0)
        .is_some());
    assert_eq!(
        mixer.recent_sounds(),
        vec![
            "pack:drill.loop",
            "base:bell",
            "base:rain",
            "base:step.stone"
        ]
    );
    assert_eq!(
        mixer.recent_entries()[0],
        ("pack:drill.loop".into(), Channel::Blocks)
    );
    assert!(mixer.recent_rev() > rev);

    // 再次提交旧声音提到最前且不重复。
    mixer.tick(200);
    assert!(mixer
        .submit(Cue::new(Sound::Step(Surface::Stone)))
        .is_some());
    assert_eq!(mixer.recent_sounds()[0], "base:step.stone");
    assert_eq!(mixer.recent_sounds().len(), 4);

    // 超过上限后按最旧淘汰。
    for i in 0..(MAX_RECENT_SOUNDS + 10) {
        mixer.tick(500);
        let id = format!("pack:snd_{i}");
        assert!(mixer.submit_id(&id, Channel::Ui, None, 1.0, 1.0).is_some());
    }
    assert_eq!(mixer.recent_sounds().len(), MAX_RECENT_SOUNDS);
    assert_eq!(
        mixer.recent_sounds()[0],
        format!("pack:snd_{}", MAX_RECENT_SOUNDS + 9)
    );
}

#[test]
fn preview_ignores_mute_and_cooldown_but_respects_volume_and_focus() {
    let mut mixer = Mixer::new(SoundTable::default());
    let mut rec = Recorder::default();
    assert!(mixer
        .submit(Cue::new(Sound::Step(Surface::Stone)))
        .is_some());
    let before_recent = mixer.recent_sounds();
    mixer.set_sound_muted("base:step.stone", true);
    mixer.set_master(0.5);
    mixer.set_channel(Channel::Movement, 0.5);

    // 即使在冷却内且已单独静音，试听仍会发声并乘上总音量与分类音量。
    let play = mixer
        .preview_id("base:step.stone", Channel::Ui, &mut rec)
        .expect("试听不应受单独静音和冷却拦截");
    assert_eq!(play.sound, Some(Sound::Step(Surface::Stone)));
    assert_eq!(play.channel, Channel::Movement);
    assert!((play.volume - 0.25).abs() < 1e-6);
    assert_eq!(rec.played.len(), 1);
    assert_eq!(mixer.recent_sounds(), before_recent);

    // 分类音量为 0、总音量为 0、失焦静音分别返回明确原因。
    mixer.set_channel(Channel::Movement, 0.0);
    assert_eq!(
        mixer.preview_id("base:step.stone", Channel::Movement, &mut rec),
        Err(PreviewBlocked::ChannelZero(Channel::Movement))
    );
    mixer.set_channel(Channel::Movement, 1.0);
    mixer.set_master(0.0);
    assert_eq!(
        mixer.preview_id("base:step.stone", Channel::Movement, &mut rec),
        Err(PreviewBlocked::MasterZero)
    );
    mixer.set_master(1.0);
    mixer.set_mute_unfocused(true);
    mixer.set_focused(false);
    assert_eq!(
        mixer.preview_id("base:step.stone", Channel::Movement, &mut rec),
        Err(PreviewBlocked::Unfocused)
    );
    assert_eq!(rec.played.len(), 1);
}
