//! `plant` 模块单元测试。

use super::*;

#[test]
fn order_faces_prefers_non_usable_support_over_usable_machine() {
    let machine = BlockPos::new(1, 70, 0);
    let floor = BlockPos::new(0, 69, 0);
    let side = BlockPos::new(-1, 70, 0);
    let mut faces = vec![
        (true, 0.95, machine, Vec3::ZERO),
        (false, 0.50, floor, Vec3::ZERO),
        (false, 0.80, side, Vec3::ZERO),
    ];
    order_faces(&mut faces);
    let got: Vec<_> = faces.iter().map(|f| f.2).collect();
    assert_eq!(got, vec![side, floor, machine]);
}

#[test]
fn matches_placed_accepts_oriented_variants_and_unloaded_memory() {
    assert!(matches_placed(
        false,
        Some("base:assembler:south"),
        None,
        "assembler"
    ));
    assert!(matches_placed(
        false,
        Some("base:furnace:east"),
        None,
        "furnace"
    ));
    assert!(matches_placed(
        true,
        Some("base:custom_block"),
        None,
        "assembler"
    ));
    assert!(matches_placed(
        false,
        Some("base:cable_t2"),
        None,
        "base:cable_t2"
    ));
    assert!(!matches_placed(
        false,
        Some("base:assembler_t2:south"),
        None,
        "assembler"
    ));
    assert!(!matches_placed(
        false,
        Some("base:air"),
        Some("assembler"),
        "assembler"
    ));
    assert!(matches_placed(false, None, Some("assembler"), "assembler"));
    assert!(matches_placed(
        false,
        None,
        Some("base:assembler:west"),
        "assembler"
    ));
    assert!(!matches_placed(false, None, Some("melter_t2"), "caster_t2"));
    assert!(!matches_placed(false, None, None, "assembler"));
}
