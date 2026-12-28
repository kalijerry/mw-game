use mw_audio::{
    surface_of, synth, Backend, Category, Cue, MachineNoise, Mixer, Recorder, Sound, SoundTable,
    Stepper, Surface, Surroundings,
};
mod every_sound_has_recorded_files_in_the_default_pack_ops;

#[test]
fn surfaces_follow_block_names() {
    assert_eq!(surface_of("base:stone"), Surface::Stone);
    assert_eq!(surface_of("base:grass_block"), Surface::Grass);
    assert_eq!(surface_of("base:ore_iron"), Surface::Metal);
    assert_eq!(surface_of("base:planks"), Surface::Wood);
    assert_eq!(surface_of("base:water"), Surface::Water);
    assert_eq!(surface_of("base:???"), Surface::Stone);
    // 生态地表、流体管道、砂岩、金属箱钟、冰与花草等易误判方块回归核对。
    assert_eq!(surface_of("base:biome_surface_boreal"), Surface::Grass);
    assert_eq!(surface_of("base:biome_surface_birch"), Surface::Grass);
    assert_eq!(surface_of("base:biome_surface_riverbank"), Surface::Dirt);
    assert_eq!(surface_of("base:biome_surface_gravel_flat"), Surface::Sand);
    assert_eq!(surface_of("base:fluid_pipe_t1"), Surface::Metal);
    assert_eq!(surface_of("base:boiler_water_tank_t2"), Surface::Metal);
    assert_eq!(surface_of("base:chest_iron"), Surface::Metal);
    assert_eq!(surface_of("base:bronze_bell"), Surface::Metal);
    assert_eq!(surface_of("base:sandstone"), Surface::Stone);
    assert_eq!(surface_of("base:moss_stone"), Surface::Stone);
    assert_eq!(surface_of("base:ice"), Surface::Glass);
    assert_eq!(surface_of("base:catwalk_glass"), Surface::Glass);
    assert_eq!(surface_of("base:farmland"), Surface::Dirt);
    assert_eq!(surface_of("base:ore_clay"), Surface::Dirt);
    assert_eq!(surface_of("base:flora_water_lily"), Surface::Grass);
    assert_eq!(surface_of("base:bloom_gold"), Surface::Grass);
}

#[test]
fn table_falls_back_up_the_name_and_rotates_files() {
    let t = SoundTable::parse("# 注释\nstep = a.wav, b.wav\nstep.wood = w.wav\n坏行\n");
    assert_eq!(t.files("step.wood").unwrap(), ["w.wav"]);
    assert_eq!(t.files("step.stone").unwrap(), ["a.wav", "b.wav"]);
    assert_eq!(t.pick("step.stone", 3), Some("b.wav"));
    assert!(t.files("hurt").is_none());
}

#[test]
fn mixer_applies_cooldown_volume_and_voice_cap() {
    let mut m = Mixer::new(SoundTable::parse("dig = d.wav"));
    let mut rec = Recorder::default();
    let cue = Cue::new(Sound::Dig(Surface::Stone)).volume(0.5);
    assert!(m.emit(cue, &mut rec));
    assert!(!m.emit(cue, &mut rec), "冷却内不重复");
    m.tick(100);
    assert!(m.emit(cue, &mut rec));
    assert_eq!(rec.played[0].file.as_deref(), Some("d.wav"));
    assert!((0.4..=0.5).contains(&rec.played[0].volume));

    m.set_category(Category::Blocks, 0.0);
    m.tick(100);
    assert!(!m.emit(cue, &mut rec), "分类静音");

    let mut m = Mixer::new(SoundTable::default());
    let surfaces = [
        Surface::Stone,
        Surface::Dirt,
        Surface::Grass,
        Surface::Sand,
        Surface::Wood,
        Surface::Metal,
        Surface::Glass,
        Surface::Water,
    ];
    let mut n = 0;
    for s in surfaces {
        for mk in [Sound::Step, Sound::Dig, Sound::Place, Sound::Break] {
            n += usize::from(m.emit(Cue::new(mk(s)), &mut rec));
        }
    }
    assert_eq!(n, 16, "同时最多 16 个声音");
}

#[test]
fn stepper_steps_by_distance_and_stays_quiet_in_the_air() {
    let mut s = Stepper::default();
    let mut steps = 0;
    for _ in 0..100 {
        steps += usize::from(s.update(0.1, true, false, false, Surface::Stone).is_some());
    }
    assert_eq!(steps, 5, "走 10 格，步幅 1.7 约 5 步");
    assert!(s.update(5.0, false, false, false, Surface::Stone).is_none());
    let quiet = Stepper::default()
        .update(2.0, true, false, true, Surface::Grass)
        .unwrap();
    assert!(quiet.volume < 0.3, "潜行很轻");
}

#[test]
fn placeholder_sounds_are_deterministic_and_non_silent() {
    let mut keys: Vec<String> = [
        "stone", "dirt", "grass", "sand", "wood", "metal", "glass", "water",
    ]
    .into_iter()
    .flat_map(|s| ["step", "dig", "break", "place"].map(|a| format!("{a}.{s}")))
    .collect();
    keys.extend(
        [
            "hurt",
            "drown",
            "death",
            "eat",
            "click",
            "splash",
            "splash_out",
            "swim",
            "land",
            "rain",
            "thunder",
            "horn",
            "bell",
            "turbine",
            "machine.press",
            "machine.turn",
            "machine.shake",
            "machine.hum",
        ]
        .map(str::to_string),
    );
    for key in keys {
        let a = synth::placeholder(&key);
        assert_eq!(a, synth::placeholder(&key), "{key} 需确定性");
        assert!(a.samples.iter().any(|v| v.abs() > 0.01), "{key} 不应是静音");
        assert!(a.samples.iter().all(|v| v.abs() <= 1.0), "{key} 不应削波");
    }
    assert_ne!(
        synth::placeholder("step.stone"),
        synth::placeholder("step.dirt")
    );
    assert_ne!(
        synth::placeholder("dig.metal"),
        synth::placeholder("dig.wood")
    );
    assert_ne!(
        synth::placeholder_variant("step.grass", 0),
        synth::placeholder_variant("step.grass", 1)
    );
    let a = synth::placeholder("hurt");
    assert!(synth::repitch(&a, 2.0).samples.len() < a.samples.len());
}

#[test]
fn recorder_is_a_backend() {
    let mut r = Recorder::default();
    let b: &mut dyn Backend = &mut r;
    let mut m = Mixer::new(SoundTable::default());
    m.emit(Cue::new(Sound::Hurt), b);
    assert_eq!(r.played.len(), 1);
}

#[test]
fn wav_round_trips_and_rejects_garbage() {
    let clip = synth::placeholder("step.stone");
    let back = mw_audio::synth::Clip::from_wav(&clip.to_wav()).unwrap();
    assert_eq!(back.rate, clip.rate);
    assert_eq!(back.samples.len(), clip.samples.len());
    assert!(back
        .samples
        .iter()
        .zip(&clip.samples)
        .all(|(a, b)| (a - b).abs() < 1e-3));
    assert!(mw_audio::synth::Clip::from_wav(b"nope").is_err());
}
