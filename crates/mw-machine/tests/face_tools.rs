//! `face_tools` 单元测试：覆盖自动输出面、禁回灌、输入过滤、限单叠与配置复制卡。

use mw_machine::{
    CopyError, FaceConfig, FaceMode, InputReject, Inventory, Machine, MachineConfigCard,
    RecipeInputs,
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
fn auto_output_face_sets_out_and_rejects_out_of_range() {
    let mut cfg = FaceConfig::new();
    assert!(!cfg.set_auto_output_face(Some(6)));
    assert_eq!(cfg.auto_output_face, None);

    assert!(cfg.set_auto_output_face(Some(2)));
    assert_eq!(cfg.auto_output_face, Some(2));
    assert_eq!(cfg.face_mode(2), FaceMode::Out);
    assert!(cfg.can_output(2));
    assert!(!cfg.can_input(2));

    assert!(cfg.set_auto_output_face(None));
    assert_eq!(cfg.auto_output_face, None);
}

#[test]
fn forbid_output_backfeed_rejects_output_faces() {
    let mut cfg = FaceConfig::new();
    assert!(cfg.set_auto_output_face(Some(1)));
    cfg.set_face_mode(3, FaceMode::Out);
    cfg.set_face_mode(4, FaceMode::Closed);

    // 关闭禁回灌时：Out 面仍因模式关闭而返回 FaceClosed
    assert_eq!(
        cfg.check_input(1, 10, 0, 5, None),
        Err(InputReject::FaceClosed)
    );

    // 开启禁回灌时：自动输出面与仅输出面明确返回 Backfeed
    assert!(cfg.toggle_forbid_output_backfeed());
    assert_eq!(
        cfg.check_input(1, 10, 0, 5, None),
        Err(InputReject::Backfeed)
    );
    assert_eq!(
        cfg.check_input(3, 10, 0, 5, None),
        Err(InputReject::Backfeed)
    );
    assert_eq!(
        cfg.check_input(4, 10, 0, 5, None),
        Err(InputReject::FaceClosed)
    );
    assert_eq!(
        cfg.check_input(6, 10, 0, 5, None),
        Err(InputReject::InvalidFace)
    );

    // 双向面正常放行
    assert_eq!(cfg.check_input(0, 10, 0, 5, None), Ok(5));
}

#[test]
fn recipe_filter_and_single_stack_limit_clamp_input() {
    let mut cfg = FaceConfig::new();
    assert!(cfg.toggle_filter_to_recipe());
    cfg.set_single_stack_limit(Some(64));

    let allowed = [2, 5];
    assert_eq!(
        cfg.check_input(0, 3, 0, 10, Some(&allowed)),
        Err(InputReject::FilteredOut)
    );
    assert_eq!(cfg.accepts_input_amount(0, 3, 0, 10, Some(&allowed)), 0);

    // 剩余空间 24，来料 40 只接收 24
    assert_eq!(cfg.check_input(0, 5, 40, 40, Some(&allowed)), Ok(24));
    assert_eq!(cfg.accepts_input_amount(0, 5, 40, 40, Some(&allowed)), 24);

    // 已达单叠上限时拒绝
    assert_eq!(
        cfg.check_input(0, 5, 64, 1, Some(&allowed)),
        Err(InputReject::StackLimitReached)
    );
    assert_eq!(
        cfg.check_input(0, 5, 80, 1, Some(&allowed)),
        Err(InputReject::StackLimitReached)
    );
}

#[test]
fn config_card_captures_pastes_compatible_and_rejects_incompatible() {
    let mut table = RecipeInputs::new();
    table.insert(7, Arc::from([1u32, 4u32]));

    let mut src = make_machine(table.clone());
    src.set_recipe_choice(Some(7));

    let mut src_cfg = FaceConfig::new();
    assert!(src_cfg.set_auto_output_face(Some(0)));
    src_cfg.set_face_mode(5, FaceMode::In);
    src_cfg.toggle_forbid_output_backfeed();
    src_cfg.toggle_filter_to_recipe();
    src_cfg.set_single_stack_limit(Some(16));
    src.set_faces(src_cfg.faces);

    let card = MachineConfigCard::capture_machine("furnace", &src, src_cfg.clone());
    assert_eq!(card.recipe_id, Some(7));
    assert_eq!(card.allowed_inputs, Some(vec![1, 4]));
    assert!(card.is_compatible("furnace"));
    assert!(!card.is_compatible("crusher"));

    // 拒绝不兼容目标且不改其状态
    let mut wrong = make_machine(table.clone());
    let mut wrong_cfg = FaceConfig::new();
    assert_eq!(
        card.apply_to_machine("crusher", &mut wrong, &mut wrong_cfg),
        Err(CopyError::IncompatibleKind)
    );
    assert_eq!(wrong.recipe_choice(), None);
    assert_eq!(wrong.faces(), 0);
    assert_eq!(wrong_cfg, FaceConfig::new());

    // 粘贴到同类机器后配方、面设置与过滤规则一致
    let mut dst = make_machine(table);
    let mut dst_cfg = FaceConfig::new();
    assert_eq!(
        card.apply_to_machine("furnace", &mut dst, &mut dst_cfg),
        Ok(())
    );
    assert_eq!(dst.recipe_choice(), Some(7));
    assert_eq!(dst.faces(), src_cfg.faces);
    assert_eq!(dst_cfg, src_cfg);
    assert!(dst.accepts_input(1));
    assert!(dst.accepts_input(4));
    assert!(!dst.accepts_input(9));
}
