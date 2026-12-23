//! `armor_build` 单元测试：条带 `0°/90°` 旋转、同轴成条连通高亮、自动止裂与维修校验。

use super::*;
use mw_fleet::CellDamage;
use mw_space_store::Spaces;
use mw_world::{BlockDef, BlockId, BlockRegistry, StateKind};

fn test_registry_and_space() -> (Registry, Spaces, SpaceKey, BlockId) {
    let mut reg = Registry::new();
    let base = reg
        .register_stateful(BlockDef::solid("base:armor_plate", 1), StateKind::Axis)
        .expect("register armor_plate");
    // Axis 变体：0 => Y, 1 => X, 2 => Z
    let plate_x = reg.variant(base, 1).unwrap_or(base);
    let plate_z = reg.variant(base, 2).unwrap_or(base);

    let mut spaces = Spaces::default();
    let key = spaces.create(None);
    let space = spaces.get_mut(key).unwrap();
    // 沿 X 轴摆两块同轴板 [1,0,0] 与 [3,0,0]，留出中间预览格 [2,0,0]。
    space.set(BlockPos::new(1, 0, 0), plate_x);
    space.set(BlockPos::new(3, 0, 0), plate_x);
    // 在预览格下方 [2,-1,0] 放一块正交 Z 轴板，构成 0°/90° 自动止裂。
    space.set(BlockPos::new(2, -1, 0), plate_z);
    (reg, spaces, key, plate_x)
}

#[test]
fn rotate_strip_toggles_orthogonally_and_maps_overlay_axis() {
    let mut st = ArmorBuildState::default();
    assert_eq!(st.strip_dir(), ArmorStripDir::U);
    assert_eq!(st.strip_dir().to_overlay_axis(), OverlayStripAxis::U);
    assert_eq!(st.rotate_strip(), ArmorStripDir::V);
    assert_eq!(st.strip_dir().to_overlay_axis(), OverlayStripAxis::V);
    assert_eq!(st.rotate_strip(), ArmorStripDir::U);
    assert_ne!(
        ArmorStripDir::U.local_axis(2),
        ArmorStripDir::V.local_axis(2)
    );
}

#[test]
fn coaxial_strip_and_cross_ply_auto_arrest_feedback() {
    let (reg, mut spaces, key, plate_x) = test_registry_and_space();
    let mut st = ArmorBuildState::default();

    // 面 2 (+Y) 的 U 方向是 +X：同时连成 3 格长条，且与下方 Z 轴板正交止裂。
    let space = spaces.get(key).unwrap();
    let preview_u = st.compute_preview(space, &reg, [2, 0, 0], 2);
    assert_eq!(preview_u.strip_len, 3);
    assert_eq!(preview_u.connected_cells, vec![[1, 0, 0], [3, 0, 0]]);
    assert!(preview_u.auto_arrest);
    assert_eq!(preview_u.arrest_neighbors, vec![[2, -1, 0]]);
    assert_eq!(preview_u.link_kind, ArmorLinkKind::CrossPlyArrest);

    // 远离正交板 [2,-1,0] 的同轴位置仅呈现 CoaxialStrip。
    let plain_key = spaces.create(None);
    spaces
        .get_mut(plain_key)
        .unwrap()
        .set(BlockPos::new(1, 0, 0), plate_x);
    let plain_space = spaces.get(plain_key).unwrap();
    let preview_plain = st.compute_preview(plain_space, &reg, [2, 0, 0], 2);
    assert_eq!(preview_plain.strip_len, 2);
    assert!(!preview_plain.auto_arrest);
    assert_eq!(preview_plain.link_kind, ArmorLinkKind::CoaxialStrip);
}

#[test]
fn field_repair_plans_validate_against_armor_state() {
    let mut st = ArmorBuildState::default();
    let key = SpaceKey(4);
    let mut armor = ArmorState::new();
    armor.set_cell_damage(
        [0, 1, 0],
        CellDamage {
            dent_q: -320,
            strain_q: 100,
            normal_offset: [0.0; 3],
        },
    );
    armor.mark_seam_severed(SeamId(2));

    let weld_ok = st.plan_repair(
        key,
        FieldRepairKind::SpotWeld,
        None,
        Some(SeamId(2)),
        &armor,
    );
    assert!(weld_ok.valid);
    let weld_bad = st.plan_repair(
        key,
        FieldRepairKind::SpotWeld,
        None,
        Some(SeamId(9)),
        &armor,
    );
    assert!(!weld_bad.valid);

    let hammer_ok = st.plan_repair(
        key,
        FieldRepairKind::HammerDent,
        Some([0, 1, 0]),
        None,
        &armor,
    );
    assert!(hammer_ok.valid);
    let hammer_bad = st.plan_repair(
        key,
        FieldRepairKind::HammerDent,
        Some([9, 9, 9]),
        None,
        &armor,
    );
    assert!(!hammer_bad.valid);

    let patch_ok = st.plan_repair(
        key,
        FieldRepairKind::PatchPlate,
        None,
        Some(SeamId(2)),
        &armor,
    );
    assert!(patch_ok.valid);
    let patch_none = st.plan_repair(key, FieldRepairKind::PatchPlate, None, None, &armor);
    assert!(!patch_none.valid);
}
