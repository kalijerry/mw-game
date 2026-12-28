//! 直传组（传动轴）：只画直线贯通的臂，拐角两段各自断开。

use super::*;

/// 返回放了一根轴和给定邻居的掩码；`Face::ALL` 顺序：+X、-X、+Y、-Y、+Z、-Z。
fn mask_of(neighbours: &[[i32; 3]]) -> u8 {
    let mut r = Registry::new();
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
    let mut blocks = vec![(c, shaft)];
    blocks.extend(
        neighbours
            .iter()
            .map(|d| (c.offset(d.map(Into::into)), shaft)),
    );
    connection_mask(&world(&blocks), &r, c)
}

#[test]
fn a_line_is_joined_and_a_corner_is_not() {
    assert_eq!(mask_of(&[[1, 0, 0]]), 0b000001, "直线的一端");
    assert_eq!(mask_of(&[[1, 0, 0], [-1, 0, 0]]), 0b000011, "直线中段");
    assert_eq!(mask_of(&[[1, 0, 0], [0, 0, 1]]), 0, "拐角两边都不画");
    assert_eq!(
        mask_of(&[[1, 0, 0], [-1, 0, 0], [0, 0, 1]]),
        0b000011,
        "丁字只画贯通的那根"
    );
    assert_eq!(
        mask_of(&[[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]),
        0b110011,
        "两根交叉的直轴都画"
    );
}
