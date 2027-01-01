//! [`crate::world_opts`] 的编码、边界与极限硬核锁定测试。

use crate::{
    decode_fallen_players, decode_flat_layers, encode_fallen_players, encode_flat_layers,
    Difficulty, FlatLayer, GameMode, WorldOptions, WorldPresetKind,
};
use std::collections::BTreeSet;

#[test]
fn world_options_roundtrip_text_and_bytes() {
    let opts = WorldOptions {
        difficulty: Difficulty::Easy,
        hardcore: false,
        initial_mode: GameMode::Adventure,
        bonus_chest: true,
        bonus_chest_placed: true,
        preset: WorldPresetKind::Flat,
        landscape: None,
        flat_layers: vec![
            FlatLayer::new("bedrock", 2).unwrap(),
            FlatLayer::new("stone", 12).unwrap(),
            FlatLayer::new("grass", 1).unwrap(),
        ],
        single_biome: "red_sand".to_owned(),
    };
    let text = opts.encode_text();
    assert_eq!(WorldOptions::decode_text(&text).unwrap(), opts);
    assert_eq!(WorldOptions::from_bytes(&opts.to_bytes()).unwrap(), opts);
    assert_eq!(opts.preset_string(), "flat:bedrock*2,stone*12,grass*1");
}

#[test]
fn world_opts_landscape_pins_an_id_and_digest_without_changing_legacy_text() {
    let legacy = "difficulty=normal;hardcore=0;mode=survival;bonus_chest=0;bonus_placed=0;preset=standard;flat=bedrock*1,stone*60,dirt*3,grass*1;biome=meadow";
    assert_eq!(WorldOptions::default().encode_text(), legacy);
    for preset in WorldPresetKind::ALL {
        let text = legacy.replace("preset=standard", &format!("preset={}", preset.word()));
        assert_eq!(
            WorldOptions::decode_text(&text).unwrap().encode_text(),
            text
        );
    }
    let text =
        format!("{legacy};landscape=coast:presets/dry/bay.2;landscape_digest=00000123feed4567");
    let opts = WorldOptions::decode_text(&text).unwrap();
    assert_eq!(opts.preset_string(), "coast:presets/dry/bay.2");
    assert_eq!(opts.landscape.as_ref().unwrap().digest, 0x123feed4567);
    assert_eq!(opts.encode_text(), text);
    assert_eq!(WorldOptions::from_bytes(&opts.to_bytes()).unwrap(), opts);
}

#[test]
fn world_opts_reject_ambiguous_landscape_requests() {
    let valid = "landscape=coast:presets/bay;landscape_digest=00000123feed4567";
    for bad in [
        valid.replace("coast:presets/bay", ""),
        valid.replace("coast:presets/bay", "flat"),
        valid.replace("bay", "../bay"),
        valid.replace("bay", "bay//north"),
        valid.replace("bay", "bay\n"),
        valid.replace("feed", "+ted"),
        valid.replace("00000", ""),
        format!("preset=flat;{valid}"),
        format!("{valid};{valid}"),
        format!("{valid};landscape_digest=00000123feed4567"),
        "landscape=coast:presets/bay".into(),
        "landscape_digest=0000000000000001".into(),
    ] {
        assert!(WorldOptions::decode_text(&bad).is_err(), "{bad}");
    }
}

#[test]
fn hardcore_locks_difficulty_and_rejects_downgrade() {
    let mut opts = WorldOptions {
        hardcore: true,
        difficulty: Difficulty::Peaceful,
        ..WorldOptions::default()
    };
    assert_eq!(opts.effective_difficulty(), Difficulty::Hard);
    assert!(opts.set_difficulty(Difficulty::Easy).is_err());
    assert!(opts.set_difficulty(Difficulty::Hard).is_ok());
    let decoded = WorldOptions::decode_text(&opts.encode_text()).unwrap();
    assert!(decoded.hardcore);
    assert_eq!(decoded.difficulty, Difficulty::Hard);
}

#[test]
fn flat_layers_reject_zero_overflow_and_bad_tokens() {
    assert!(FlatLayer::new("stone", 0).is_err());
    assert!(FlatLayer::new("stone", 257).is_err());
    assert!(decode_flat_layers("bedrock*200,stone*100").is_err());
    assert!(decode_flat_layers(&vec!["stone*1"; 17].join(",")).is_err());
    assert!(decode_flat_layers("stone").is_err());
    assert!(encode_flat_layers(&[]).is_err());
    assert!(
        WorldOptions::from_bytes(&[b'M', b'W', b'W', b'O', 1, 0xff, 0xff, 0xff, 0xff]).is_err()
    );
    assert!(decode_fallen_players(&[b'M', b'W', b'H', b'F', 0xff, 0xff, 0xff, 0xff]).is_err());
    let ok = decode_flat_layers("bedrock*1,dirt*4,grass*1").unwrap();
    assert_eq!(encode_flat_layers(&ok).unwrap(), "bedrock*1,dirt*4,grass*1");
}

#[test]
fn fallen_players_roundtrip_and_reject_truncation() {
    let mut set = BTreeSet::new();
    set.insert(42);
    set.insert(7);
    let bytes = encode_fallen_players(&set);
    assert_eq!(decode_fallen_players(&bytes).unwrap(), set);
    assert!(decode_fallen_players(&bytes[..bytes.len() - 1]).is_err());
    assert!(decode_fallen_players(b"BAD!").is_err());
}

#[test]
fn gamemode_words_parse_all_four_modes() {
    for (word, expected) in [
        ("survival", GameMode::Survival),
        ("s", GameMode::Survival),
        ("0", GameMode::Survival),
        ("creative", GameMode::Creative),
        ("c", GameMode::Creative),
        ("1", GameMode::Creative),
        ("adventure", GameMode::Adventure),
        ("a", GameMode::Adventure),
        ("2", GameMode::Adventure),
        ("spectator", GameMode::Spectator),
        ("sp", GameMode::Spectator),
        ("3", GameMode::Spectator),
    ] {
        assert_eq!(GameMode::from_word(word), Some(expected), "{word}");
    }
    assert_eq!(GameMode::from_word("unknown"), None);
}
