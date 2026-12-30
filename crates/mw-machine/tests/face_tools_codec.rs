//! `face_tools_codec` 单元测试：验证紧凑二进制编解码往返、规范化与严格校验。

use mw_machine::{
    decode_config_card, decode_face_config, encode_config_card, encode_face_config,
    validate_config_card, CardCodecError, FaceConfig, FaceMode, MachineConfigCard,
    CONFIG_CARD_MAGIC, CONFIG_CARD_VERSION, MAX_ALLOWED_INPUTS, MAX_KIND_BYTES,
};

#[test]
fn face_config_roundtrip_default_and_full() {
    let default_cfg = FaceConfig::new();
    let encoded_default = encode_face_config(&default_cfg).unwrap();
    assert_eq!(encoded_default.len(), 3);
    assert_eq!(decode_face_config(&encoded_default), Ok(default_cfg));

    let mut full = FaceConfig::new();
    full.set_face_mode(0, FaceMode::In);
    full.set_face_mode(2, FaceMode::Out);
    full.set_face_mode(5, FaceMode::Closed);
    assert!(full.set_auto_output_face(Some(3)));
    full.toggle_forbid_output_backfeed();
    full.toggle_filter_to_recipe();
    full.set_single_stack_limit(Some(48));

    let encoded_full = encode_face_config(&full).unwrap();
    assert_eq!(encoded_full.len(), 8);
    assert_eq!(decode_face_config(&encoded_full), Ok(full));
}

#[test]
fn face_config_rejects_invalid_bits_and_trailing_bytes() {
    let mut bad_mask = FaceConfig::new();
    bad_mask.faces = 0x1000;
    assert_eq!(
        encode_face_config(&bad_mask),
        Err(CardCodecError::InvalidFacesMask)
    );

    let mut bad_face = FaceConfig::new();
    bad_face.auto_output_face = Some(6);
    assert_eq!(
        encode_face_config(&bad_face),
        Err(CardCodecError::InvalidAutoOutputFace(6))
    );

    let bytes_unknown_flag = [0x00, 0x00, 0x10];
    assert_eq!(
        decode_face_config(&bytes_unknown_flag),
        Err(CardCodecError::UnknownFlags(0x10))
    );

    let bytes_bad_face = [0x00, 0x00, 0x04, 6];
    assert_eq!(
        decode_face_config(&bytes_bad_face),
        Err(CardCodecError::InvalidAutoOutputFace(6))
    );

    let mut trailing = encode_face_config(&FaceConfig::new()).unwrap();
    trailing.push(0);
    assert_eq!(
        decode_face_config(&trailing),
        Err(CardCodecError::MalformedPayload)
    );
}

#[test]
fn config_card_roundtrip_and_canonical_allowed_inputs() {
    let mut cfg = FaceConfig::new();
    assert!(cfg.set_auto_output_face(Some(1)));
    cfg.toggle_forbid_output_backfeed();
    cfg.toggle_filter_to_recipe();
    cfg.set_single_stack_limit(Some(32));

    let card_a = MachineConfigCard {
        machine_kind: "smelter".into(),
        recipe_id: Some(12),
        face_config: cfg.clone(),
        allowed_inputs: Some(vec![9, 3, 9, 1]),
    };
    let card_b = MachineConfigCard::capture("smelter", Some(12), cfg, Some(vec![1, 3, 9]));

    let bytes_a = encode_config_card(&card_a).unwrap();
    let bytes_b = encode_config_card(&card_b).unwrap();
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(&bytes_a[..4], &CONFIG_CARD_MAGIC);
    assert_eq!(bytes_a[4], CONFIG_CARD_VERSION);

    let decoded = decode_config_card(&bytes_a).unwrap();
    assert_eq!(decoded, card_b);
}

#[test]
fn config_card_validation_rejects_bad_headers_and_limits() {
    let valid = MachineConfigCard::capture("crusher", None, FaceConfig::new(), None);
    let mut bytes = encode_config_card(&valid).unwrap();

    // 魔数错误
    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        decode_config_card(&bad_magic),
        Err(CardCodecError::BadMagic)
    );

    // 版本号不支持
    let mut bad_ver = bytes.clone();
    bad_ver[4] = CONFIG_CARD_VERSION + 1;
    assert_eq!(
        decode_config_card(&bad_ver),
        Err(CardCodecError::UnsupportedVersion(CONFIG_CARD_VERSION + 1))
    );

    // 尾部多出字节
    bytes.push(0xaa);
    assert_eq!(
        decode_config_card(&bytes),
        Err(CardCodecError::MalformedPayload)
    );

    // 截断头部
    assert_eq!(
        decode_config_card(&bytes[..3]),
        Err(CardCodecError::BadMagic)
    );

    // 空机器种类或超长机器种类
    let empty_kind = MachineConfigCard::capture("", None, FaceConfig::new(), None);
    assert_eq!(
        validate_config_card(&empty_kind),
        Err(CardCodecError::InvalidKind)
    );
    let long_kind = MachineConfigCard::capture(
        "a".repeat(MAX_KIND_BYTES + 1),
        None,
        FaceConfig::new(),
        None,
    );
    assert_eq!(
        validate_config_card(&long_kind),
        Err(CardCodecError::InvalidKind)
    );

    // 过滤清单超限
    let too_many = MachineConfigCard {
        machine_kind: "mixer".into(),
        recipe_id: None,
        face_config: FaceConfig::new(),
        allowed_inputs: Some((0..=(MAX_ALLOWED_INPUTS as u32)).collect()),
    };
    assert_eq!(
        encode_config_card(&too_many),
        Err(CardCodecError::TooManyAllowedInputs(MAX_ALLOWED_INPUTS + 1))
    );
}

#[test]
fn config_card_rejects_non_utf8_kind_and_bad_option_tag() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&CONFIG_CARD_MAGIC);
    bytes.push(CONFIG_CARD_VERSION);
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&[0xff, 0xfe]);
    assert_eq!(decode_config_card(&bytes), Err(CardCodecError::InvalidKind));

    let valid = MachineConfigCard::capture("press", None, FaceConfig::new(), None);
    let mut bad_tag = encode_config_card(&valid).unwrap();
    // 跳过 magic(4) + ver(1) + kind_len(4) + "press"(5) = 14
    bad_tag[14] = 2;
    assert_eq!(
        decode_config_card(&bad_tag),
        Err(CardCodecError::MalformedPayload)
    );
}
