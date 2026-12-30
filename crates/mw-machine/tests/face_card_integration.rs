//! 机器面调试工具与配置复制卡的跨模块集成测试。
//!
//! 覆盖 `face_mode`、`face_tools` 与 `face_tools_codec` 的组合状态转移、
//! 优先级边界、完整复制-校验-编解码-粘贴闭环及各类畸形输入拒绝。

use mw_machine::{
    decode_config_card, decode_face_config, encode_config_card, encode_face_config,
    validate_config_card, validate_face_config, CardCodecError, CopyError, FaceConfig, FaceMode,
    InputReject, Inventory, Machine, MachineConfigCard, RecipeInputs, CONFIG_CARD_MAGIC,
    CONFIG_CARD_VERSION, FACE_STEPS, MAX_ALLOWED_INPUTS, MAX_KIND_BYTES,
};
use mw_power::Port;
use std::sync::Arc;

fn make_machine(inputs: RecipeInputs) -> Machine {
    let port = Port {
        node: 0,
        tier: 1,
        width: 1,
        seq: 0,
    };
    Machine::new(1, 1, port, Inventory::new(64), Inventory::new(64))
        .with_recipe_inputs(Arc::new(inputs))
}

#[test]
fn auto_output_face_switching_and_bounds() {
    let mut cfg = FaceConfig::new();
    assert_eq!(cfg.auto_output_face, None);
    assert_eq!(cfg.face_mode(FACE_STEPS.len()), FaceMode::Closed);
    assert!(!cfg.can_output(FACE_STEPS.len()) && !cfg.can_input(FACE_STEPS.len()));

    for face in 0..FACE_STEPS.len() {
        assert!(cfg.set_auto_output_face(Some(face)));
        assert_eq!(cfg.auto_output_face, Some(face));
        assert_eq!(cfg.face_mode(face), FaceMode::Out);
        assert!(cfg.can_output(face) && !cfg.can_input(face));
        assert!(!cfg.set_auto_output_face(Some(FACE_STEPS.len())));
        assert!(!cfg.set_auto_output_face(Some(usize::MAX)));
        assert_eq!(cfg.auto_output_face, Some(face));
    }

    // 切换走后先前设成 Out 的面保持 Out，清除 auto_output_face 也不复位面模式。
    assert!((0..FACE_STEPS.len()).all(|f| cfg.face_mode(f) == FaceMode::Out));
    assert!(cfg.set_auto_output_face(None));
    assert_eq!(cfg.auto_output_face, None);
    assert_eq!(cfg.face_mode(5), FaceMode::Out);
    cfg.set_face_mode(5, FaceMode::Both);
    assert!(cfg.can_input(5) && cfg.can_output(5));
}

#[test]
fn forbid_backfeed_priority_and_override_combinations() {
    let mut cfg = FaceConfig::new();
    cfg.set_face_mode(0, FaceMode::Both);
    cfg.set_face_mode(1, FaceMode::In);
    cfg.set_face_mode(2, FaceMode::Out);
    cfg.set_face_mode(3, FaceMode::Closed);
    assert!(cfg.set_auto_output_face(Some(4)));
    cfg.set_face_mode(4, FaceMode::Both);
    let faces_before = cfg.faces;
    cfg.set_face_mode(6, FaceMode::Closed);
    assert_eq!(cfg.faces, faces_before);

    // 禁回灌关闭时：面 4 仍因 auto_output_face 可输出，且因 Both 可输入。
    assert!(!cfg.forbid_output_backfeed && cfg.can_output(4) && cfg.can_input(4));
    assert_eq!(
        cfg.check_input(2, 1, 0, 5, None),
        Err(InputReject::FaceClosed)
    );
    assert_eq!(
        cfg.check_input(3, 1, 0, 5, None),
        Err(InputReject::FaceClosed)
    );

    // 优先级：InvalidFace > Backfeed > FaceClosed > FilteredOut > StackLimitReached。
    assert!(cfg.toggle_forbid_output_backfeed() && cfg.toggle_filter_to_recipe());
    cfg.set_single_stack_limit(Some(0));
    let allowed = [10u32];
    let cases = [
        (6, 99, 10, InputReject::InvalidFace),
        (2, 99, 10, InputReject::Backfeed),
        (4, 99, 10, InputReject::Backfeed),
        (3, 99, 10, InputReject::FaceClosed),
        (1, 99, 10, InputReject::FilteredOut),
        (1, 10, 0, InputReject::StackLimitReached),
    ];
    for (face, item, cur, err) in cases {
        assert_eq!(
            cfg.check_input(face, item, cur, 5, Some(&allowed)),
            Err(err)
        );
    }
    assert_eq!(cfg.accepts_input_amount(1, 10, 0, 5, Some(&allowed)), 0);

    // 关闭禁回灌后，面 4 再次允许符合配方与上限的输入。
    assert!(!cfg.toggle_forbid_output_backfeed());
    cfg.set_single_stack_limit(Some(8));
    assert_eq!(cfg.check_input(4, 10, 5, 10, Some(&allowed)), Ok(3));
}

#[test]
fn recipe_filter_and_single_stack_limit_boundaries() {
    let mut cfg = FaceConfig::new();
    cfg.set_face_mode(0, FaceMode::In);
    assert!(cfg.toggle_filter_to_recipe());

    // None 不限原料；空切片（纯流体配方）拒绝所有固体。
    assert_eq!(cfg.check_input(0, 77, 0, 12, None), Ok(12));
    assert_eq!(
        cfg.check_input(0, 77, 0, 12, Some(&[])),
        Err(InputReject::FilteredOut)
    );

    let allowed = [2u32, 5, 9];
    cfg.set_single_stack_limit(Some(10));
    assert_eq!(cfg.check_input(0, 5, 0, 0, Some(&allowed)), Ok(0));
    assert_eq!(cfg.check_input(0, 5, 0, 10, Some(&allowed)), Ok(10));
    assert_eq!(cfg.check_input(0, 5, 7, 10, Some(&allowed)), Ok(3));
    for (cur, inc) in [(10, 0), (25, 1)] {
        assert_eq!(
            cfg.check_input(0, 5, cur, inc, Some(&allowed)),
            Err(InputReject::StackLimitReached)
        );
    }

    // 关闭配方过滤后仍受限单叠约束；清除上限后完整放行。
    assert!(!cfg.toggle_filter_to_recipe());
    assert_eq!(cfg.check_input(0, 99, 6, 8, Some(&allowed)), Ok(4));
    assert_eq!(
        cfg.check_input(0, 99, 10, 1, Some(&allowed)),
        Err(InputReject::StackLimitReached)
    );
    cfg.set_single_stack_limit(None);
    assert_eq!(cfg.check_input(0, 99, 100, 50, Some(&allowed)), Ok(50));
}

#[test]
fn config_card_full_loop_capture_validate_codec_and_paste() {
    let mut table = RecipeInputs::new();
    table.insert(14, Arc::from([3u32, 7, 11]));

    let mut src = make_machine(table.clone());
    src.set_recipe_choice(Some(14));

    let mut src_cfg = FaceConfig::from_faces(0xffff);
    assert_eq!(src_cfg.faces, 0x0fff);
    src_cfg.set_face_mode(0, FaceMode::In);
    src_cfg.set_face_mode(1, FaceMode::Closed);
    src_cfg.set_face_mode(2, FaceMode::Both);
    assert!(src_cfg.set_auto_output_face(Some(3)));
    src_cfg.toggle_forbid_output_backfeed();
    src_cfg.toggle_filter_to_recipe();
    src_cfg.set_single_stack_limit(Some(24));
    src.set_faces(src_cfg.faces);

    // 复制 → 校验 → 编码 → 解码 → 规范性重编码。
    let card = MachineConfigCard::capture_machine("furnace", &src, src_cfg.clone());
    assert_eq!(validate_config_card(&card), Ok(()));
    assert_eq!(card.allowed_inputs, Some(vec![3, 7, 11]));

    let encoded = encode_config_card(&card).expect("有效配置卡应可编码");
    let decoded = decode_config_card(&encoded).expect("合法字节流应可解码");
    assert_eq!(decoded, card);
    assert_eq!(encode_config_card(&decoded).unwrap(), encoded);

    // 跨种类粘贴必须拒绝，且目标机器与面配置保持原样。
    let mut other = make_machine(table.clone());
    let mut other_cfg = FaceConfig::new();
    other_cfg.set_single_stack_limit(Some(5));
    assert_eq!(
        decoded.apply_to_machine("mixer", &mut other, &mut other_cfg),
        Err(CopyError::IncompatibleKind)
    );
    assert_eq!((other.recipe_choice(), other.faces()), (None, 0));
    assert_eq!(other_cfg.single_stack_limit, Some(5));

    // 粘贴至同类机器后，配方、六面模式、过滤规则与限单叠完全一致。
    let mut dst = make_machine(table);
    let mut dst_cfg = FaceConfig::new();
    assert_eq!(
        decoded.apply_to_machine("furnace", &mut dst, &mut dst_cfg),
        Ok(())
    );
    assert_eq!(dst.recipe_choice(), Some(14));
    assert_eq!(dst.faces(), src_cfg.faces);
    assert_eq!(dst_cfg, src_cfg);
    assert!(dst.accepts_input(3) && dst.accepts_input(7) && !dst.accepts_input(8));

    let allowed = decoded.allowed_inputs.as_deref();
    assert_eq!(
        dst_cfg.check_input(3, 3, 0, 1, allowed),
        Err(InputReject::Backfeed)
    );
    assert_eq!(
        dst_cfg.check_input(0, 8, 0, 1, allowed),
        Err(InputReject::FilteredOut)
    );
    assert_eq!(dst_cfg.check_input(0, 7, 20, 10, allowed), Ok(4));
}

#[test]
fn config_card_codec_rejects_truncation_magic_trailing_and_invalid_fields() {
    let mut cfg = FaceConfig::new();
    assert!(cfg.set_auto_output_face(Some(2)));
    cfg.toggle_forbid_output_backfeed();
    cfg.toggle_filter_to_recipe();
    cfg.set_single_stack_limit(Some(16));

    let card = MachineConfigCard {
        machine_kind: "smelter".into(),
        recipe_id: Some(9),
        face_config: cfg.clone(),
        allowed_inputs: Some(vec![8, 2, 8, 5]),
    };
    let bytes = encode_config_card(&card).expect("应可编码");

    for len in 0..bytes.len() {
        let expected = if len < CONFIG_CARD_MAGIC.len() + 1 {
            CardCodecError::BadMagic
        } else {
            CardCodecError::MalformedPayload
        };
        assert_eq!(decode_config_card(&bytes[..len]), Err(expected));
    }

    let mut bad_magic = bytes.clone();
    bad_magic[3] = b'Z';
    assert_eq!(
        decode_config_card(&bad_magic),
        Err(CardCodecError::BadMagic)
    );
    let mut bad_ver = bytes.clone();
    bad_ver[CONFIG_CARD_MAGIC.len()] = CONFIG_CARD_VERSION + 1;
    assert_eq!(
        decode_config_card(&bad_ver),
        Err(CardCodecError::UnsupportedVersion(CONFIG_CARD_VERSION + 1))
    );
    let mut trailing = bytes;
    trailing.push(0);
    assert_eq!(
        decode_config_card(&trailing),
        Err(CardCodecError::MalformedPayload)
    );

    let fc_bytes = encode_face_config(&cfg).unwrap();
    for len in 0..fc_bytes.len() {
        assert_eq!(
            decode_face_config(&fc_bytes[..len]),
            Err(CardCodecError::MalformedPayload)
        );
    }
    let bad_mask = FaceConfig {
        faces: 0x2000,
        ..cfg.clone()
    };
    assert_eq!(
        validate_face_config(&bad_mask),
        Err(CardCodecError::InvalidFacesMask)
    );
    let bad_auto = FaceConfig {
        auto_output_face: Some(255),
        ..cfg
    };
    assert_eq!(
        validate_face_config(&bad_auto),
        Err(CardCodecError::InvalidAutoOutputFace(255))
    );

    for bad_kind in ["".to_string(), "k".repeat(MAX_KIND_BYTES + 1)] {
        let bad = MachineConfigCard::capture(bad_kind, None, FaceConfig::new(), None);
        assert_eq!(validate_config_card(&bad), Err(CardCodecError::InvalidKind));
    }
    let over_inputs = MachineConfigCard {
        machine_kind: "press".into(),
        recipe_id: None,
        face_config: FaceConfig::new(),
        allowed_inputs: Some((0..=(MAX_ALLOWED_INPUTS as u32)).collect()),
    };
    assert_eq!(
        encode_config_card(&over_inputs),
        Err(CardCodecError::TooManyAllowedInputs(MAX_ALLOWED_INPUTS + 1))
    );

    let bare = MachineConfigCard::capture("press", None, FaceConfig::new(), None);
    let mut bad_tag = encode_config_card(&bare).unwrap();
    *bad_tag.last_mut().unwrap() = 2;
    assert_eq!(
        decode_config_card(&bad_tag),
        Err(CardCodecError::MalformedPayload)
    );
}
