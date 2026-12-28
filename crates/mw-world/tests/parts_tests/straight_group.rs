//! 直传组（传动轴）：只画直线贯通的臂，拐角两段各自断开。

use super::*;

/// 中心一根轴，周围按给定偏移放轴和石头，返回它的掩码。
/// `Face::ALL` 顺序：+X、-X、+Y、-Y、+Z、-Z。
fn mask_of(shafts: &[[i32; 3]], stones: &[[i32; 3]]) -> u8 {
    let mut r = Registry::new();
    let stone = r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let arm = pb([10, 6, 6], [16, 10, 10], [1; 6]);
    let shape = PartsShape::new(
        vec![pb([5, 5, 5], [11, 11, 11], [1; 6])],
        Some(Arms {
            group: STRAIGHT_GROUP,
            boxes: Face::ALL.map(|f| rotate_arm(&[arm], f)),
        }),
    )
    .unwrap();
    let shaft = r
        .register(BlockDef {
            solid: false,
            opaque: false,
            shape: Shape::Parts(Arc::new(shape)),
            ..BlockDef::solid("base:shaft", 1)
        })
        .unwrap();
    let c = BlockPos::new(5, 5, 5);
    let at = |d: &[i32; 3]| c.offset(d.map(Into::into));
    let mut blocks = vec![(c, shaft)];
    blocks.extend(shafts.iter().map(|d| (at(d), shaft)));
    blocks.extend(stones.iter().map(|d| (at(d), stone)));
    connection_mask(&world(&blocks), &r, c)
}

const FLOOR: [i32; 3] = [0, -1, 0];

#[test]
fn a_line_is_joined_and_a_corner_is_not() {
    let x = 0b000011;
    assert_eq!(mask_of(&[[1, 0, 0]], &[FLOOR]), x, "直线的一端伸满整根轴线");
    assert_eq!(mask_of(&[[1, 0, 0], [-1, 0, 0]], &[FLOOR]), x, "直线中段");
    assert_eq!(mask_of(&[[1, 0, 0], [0, 0, 1]], &[]), 0, "拐角两边都不画");
    assert_eq!(
        mask_of(&[[1, 0, 0], [-1, 0, 0], [0, 0, 1]], &[]),
        x,
        "丁字只画贯通的那根"
    );
    assert_eq!(
        mask_of(&[[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]], &[]),
        0b110011,
        "两根交叉的直轴都画"
    );
}

#[test]
fn an_arm_stops_at_a_block_that_cannot_take_drive() {
    assert_eq!(mask_of(&[], &[FLOOR]), 0, "平放在地上只有轮毂");
    let between = [[1, 0, 0], [-1, 0, 0], FLOOR];
    assert_eq!(mask_of(&[], &between), 0, "两头都接不了，不画臂");
    let one_side = mask_of(&[[-1, 0, 0]], &[[1, 0, 0]]);
    assert_eq!(one_side, 0b000010, "只朝接得上的那头伸臂");
}
