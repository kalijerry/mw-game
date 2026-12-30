//! 连锁挖掘与形状掘进配置编解码及校验集成测试。

use mw_gear::vein_shape_mining::{
    Adjacency, ConfigError, ShapeMode, VeinMiningSettings, CONFIG_MAGIC, CONFIG_VERSION,
    MAX_BLOCKS_CAP, MAX_PROTECTED_ALLOWLIST, MAX_RESERVE_CAP, MAX_STAIR_STEPS_CAP,
};

#[test]
fn roundtrip_default_and_custom_settings() {
    let default = VeinMiningSettings::default();
    let encoded = default.encode().expect("default settings must encode");
    assert_eq!(&encoded[0..4], &CONFIG_MAGIC);
    assert_eq!(encoded[4], CONFIG_VERSION);
    assert_eq!(VeinMiningSettings::decode(&encoded).unwrap(), default);

    let mut custom = VeinMiningSettings {
        vein_enabled: false,
        shape_mode: ShapeMode::Wall3x3,
        adjacency: Adjacency::Face6,
        max_blocks: 64,
        min_durability_reserve: 5,
        protect_special: true,
        stair_steps: 4,
        protected_allowlist: vec![
            "base:wood_crate".into(),
            "base:beacon_mark".into(),
            "base:wood_crate".into(),
        ],
    };
    custom.normalize_allowlist();
    assert_eq!(
        custom.protected_allowlist,
        vec!["base:beacon_mark", "base:wood_crate"]
    );
    assert!(custom.is_allowlisted("base:beacon_mark"));
    assert!(!custom.is_allowlisted("base:chest"));

    let bytes = custom.encode().expect("custom settings must encode");
    let decoded = VeinMiningSettings::decode(&bytes).expect("must decode");
    assert_eq!(decoded, custom);
}

#[test]
fn toggles_and_mode_cycle_behave_deterministically() {
    let mut cfg = VeinMiningSettings::default();
    assert!(cfg.vein_enabled);
    assert!(!cfg.toggle_vein());
    assert!(cfg.toggle_vein());

    assert_eq!(cfg.shape_mode, ShapeMode::Single);
    assert_eq!(cfg.cycle_shape_mode(), ShapeMode::Wall3x3);
    assert_eq!(cfg.cycle_shape_mode(), ShapeMode::Tunnel1x2);
    assert_eq!(cfg.cycle_shape_mode(), ShapeMode::StairDown);
    assert_eq!(cfg.cycle_shape_mode(), ShapeMode::Single);

    let mine_cfg = cfg.to_mine_config(3, 2, 1);
    assert_eq!(mine_cfg.max_blocks, usize::from(cfg.max_blocks));
    assert_eq!(mine_cfg.min_durability_reserve, cfg.min_durability_reserve);
    assert_eq!(mine_cfg.protect_special, cfg.protect_special);
    assert_eq!(mine_cfg.tool_hardness, 3);
    assert_eq!(mine_cfg.wear_per_block, 2);
    assert_eq!(mine_cfg.satiety_per_block, 1);
}

#[test]
fn validation_rejects_out_of_range_and_non_canonical_fields() {
    let bad_blocks = VeinMiningSettings {
        max_blocks: 0,
        ..VeinMiningSettings::default()
    };
    assert_eq!(bad_blocks.validate(), Err(ConfigError::InvalidMaxBlocks(0)));

    let over_blocks = VeinMiningSettings {
        max_blocks: MAX_BLOCKS_CAP + 1,
        ..VeinMiningSettings::default()
    };
    assert_eq!(
        over_blocks.validate(),
        Err(ConfigError::InvalidMaxBlocks(MAX_BLOCKS_CAP + 1))
    );

    let over_reserve = VeinMiningSettings {
        min_durability_reserve: MAX_RESERVE_CAP + 1,
        ..VeinMiningSettings::default()
    };
    assert_eq!(
        over_reserve.validate(),
        Err(ConfigError::InvalidReserve(MAX_RESERVE_CAP + 1))
    );

    let bad_steps = VeinMiningSettings {
        stair_steps: MAX_STAIR_STEPS_CAP + 1,
        ..VeinMiningSettings::default()
    };
    assert_eq!(
        bad_steps.validate(),
        Err(ConfigError::InvalidStairSteps(MAX_STAIR_STEPS_CAP + 1))
    );

    let too_many = VeinMiningSettings {
        protected_allowlist: (0..=MAX_PROTECTED_ALLOWLIST)
            .map(|i| format!("base:item_{i:02}"))
            .collect(),
        ..VeinMiningSettings::default()
    };
    assert_eq!(
        too_many.validate(),
        Err(ConfigError::TooManyAllowlistEntries(
            MAX_PROTECTED_ALLOWLIST + 1
        ))
    );

    let bad_id = VeinMiningSettings {
        protected_allowlist: vec!["Base:Bad ID".into()],
        ..VeinMiningSettings::default()
    };
    assert_eq!(
        bad_id.validate(),
        Err(ConfigError::InvalidBlockId("Base:Bad ID".into()))
    );

    let unsorted = VeinMiningSettings {
        protected_allowlist: vec!["base:z".into(), "base:a".into()],
        ..VeinMiningSettings::default()
    };
    assert_eq!(unsorted.validate(), Err(ConfigError::AllowlistNotCanonical));

    let dup = VeinMiningSettings {
        protected_allowlist: vec!["base:a".into(), "base:a".into()],
        ..VeinMiningSettings::default()
    };
    assert_eq!(dup.validate(), Err(ConfigError::AllowlistNotCanonical));
}

#[test]
fn decode_rejects_corrupt_headers_flags_and_trailing_bytes() {
    let valid = VeinMiningSettings::default().encode().unwrap();

    assert_eq!(
        VeinMiningSettings::decode(&valid[..8]),
        Err(ConfigError::Truncated)
    );

    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        VeinMiningSettings::decode(&bad_magic),
        Err(ConfigError::BadMagic)
    );

    let mut bad_ver = valid.clone();
    bad_ver[4] = 99;
    assert_eq!(
        VeinMiningSettings::decode(&bad_ver),
        Err(ConfigError::UnsupportedVersion(99))
    );

    let mut bad_flags = valid.clone();
    bad_flags[5] |= 0x80;
    assert_eq!(
        VeinMiningSettings::decode(&bad_flags),
        Err(ConfigError::UnknownFlags(0x80))
    );

    let mut bad_shape = valid.clone();
    bad_shape[6] = 9;
    assert_eq!(
        VeinMiningSettings::decode(&bad_shape),
        Err(ConfigError::InvalidShapeMode(9))
    );

    let mut bad_adj = valid.clone();
    bad_adj[7] = 5;
    assert_eq!(
        VeinMiningSettings::decode(&bad_adj),
        Err(ConfigError::InvalidAdjacency(5))
    );

    let mut trailing = valid;
    trailing.push(0xAA);
    assert_eq!(
        VeinMiningSettings::decode(&trailing),
        Err(ConfigError::TrailingBytes(1))
    );
}
