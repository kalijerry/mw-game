//! 从 `audio` 拆出：`every_sound_has_recorded_files_in_the_default_pack`、`repeats_vary_and_one_family_cannot_pile_up`、`distance_side_and_surroundings_shape_a_sound` 等。

use super::*;

#[test]
fn every_sound_has_recorded_files_in_the_default_pack() {
    let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let table = SoundTable::parse(&std::fs::read_to_string(pack.join("sounds.txt")).unwrap());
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
    let mut sounds: Vec<Sound> = surfaces
        .iter()
        .flat_map(|&s| {
            [
                Sound::Step(s),
                Sound::Dig(s),
                Sound::Break(s),
                Sound::Place(s),
            ]
        })
        .collect();
    sounds.extend([
        Sound::Land,
        Sound::Splash,
        Sound::SplashOut,
        Sound::Swim,
        Sound::Hurt,
        Sound::Drown,
        Sound::Death,
        Sound::Eat,
        Sound::Click,
        Sound::Rain,
        Sound::Thunder,
        Sound::Horn,
        Sound::Bell,
        Sound::Turbine,
        Sound::Blast,
        Sound::BlastFar,
    ]);
    sounds.extend(MachineNoise::ALL.map(Sound::Machine));
    for sound in sounds {
        let key = sound.key();
        for name in table.files(&key).unwrap_or_else(|| panic!("缺 {key}")) {
            let bytes = std::fs::read(pack.join("sounds").join(name)).unwrap();
            let clip = synth::Clip::from_wav(&bytes).unwrap();
            let peak = clip.samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05 && peak < 0.72, "{name} 峰值 {peak}");
        }
    }
}

#[test]
fn repeats_vary_and_one_family_cannot_pile_up() {
    let mut m = Mixer::new(SoundTable::parse("step = a, b, c"));
    let mut rec = Recorder::default();
    for _ in 0..40 {
        m.tick(400);
        assert!(m.emit(Cue::new(Sound::Step(Surface::Stone)), &mut rec));
    }
    assert!(rec.played.windows(2).all(|w| w[0].file != w[1].file));
    assert!(rec.played.windows(2).any(|w| w[0].pitch != w[1].pitch));
    assert!(rec.played.iter().all(|p| (0.93..=1.07).contains(&p.pitch)));

    let mut m = Mixer::new(SoundTable::default());
    let mut rec = Recorder::default();
    for s in [
        Surface::Stone,
        Surface::Dirt,
        Surface::Wood,
        Surface::Sand,
        Surface::Metal,
    ] {
        m.emit(Cue::new(Sound::Break(s)), &mut rec);
    }
    assert_eq!(rec.played.len(), 4, "同类最多四个");
    assert!(rec.played[3].volume < rec.played[0].volume, "叠上去的更轻");
}

#[test]
fn distance_side_and_surroundings_shape_a_sound() {
    let mut m = Mixer::new(SoundTable::default());
    let mut rec = Recorder::default();
    m.set_listener(Some([0.0; 3]));
    let at = |x| Cue::new(Sound::Break(Surface::Stone)).at([x, 0.0, 0.0]);
    assert!(!m.emit(at(100.0), &mut rec), "超出听距");
    assert!(m.emit(at(6.0), &mut rec));
    assert!(rec.played[0].space.pan > 0.5, "右边的声音偏右");
    m.set_surroundings(Surroundings {
        underwater: true,
        sheltered: true,
    });
    m.tick(1_000);
    assert!(m.emit(at(-6.0), &mut rec));
    assert!(rec.played[1].space.pan < -0.5 && rec.played[1].space.cutoff_hz.is_some());
    m.set_surroundings(Surroundings {
        underwater: false,
        sheltered: true,
    });
    m.tick(1_000);
    assert!(m.emit(at(1.0), &mut rec));
    assert!(rec.played[2].space.room);
}

#[test]
fn turbine_clips_join_without_a_dip_or_a_bump() {
    let clip = synth::placeholder("turbine");
    let step = (synth::TURBINE_STEP_S * clip.rate as f32) as usize;
    assert!(clip.samples.len() > step, "前后两段要叠上一截");
    let mut joined = vec![0.0f32; step * 3 + clip.samples.len()];
    for n in 0..4 {
        for (i, v) in clip.samples.iter().enumerate() {
            joined[n * step + i] += v;
        }
    }
    // 每 0.1 秒一格的响度，掐掉头尾的淡入淡出。
    let cell = clip.rate as usize / 10;
    let loud = |c: &[f32]| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt();
    let levels: Vec<f32> = joined[step / 2..step * 3]
        .chunks_exact(cell)
        .map(loud)
        .collect();
    let (low, high) = levels
        .iter()
        .fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    assert!(low > 0.1 && high < low * 1.15, "响度 {low} 到 {high}");
    assert!(joined.iter().all(|v| v.abs() < 0.9), "不能爆音");
}
