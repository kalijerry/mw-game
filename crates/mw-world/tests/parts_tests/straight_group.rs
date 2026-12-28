//! 直传组（传动轴）：轴有自己的方向，只沿这一根线伸臂。

use super::*;

const X: u32 = 1;
const Z: u32 = 2;

/// 中心一根轴向为 `own` 的轴，周围按偏移放轴（带轴向）和石头，返回中心的掩码。
/// `Face::ALL` 顺序：+X、-X、+Y、-Y、+Z、-Z。
fn mask_of(own: u32, shafts: &[([i32; 3], u32)], stones: &[[i32; 3]]) -> u8 {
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
    let first = r
        .register_stateful(BlockDef::solid("base:shaft", 1), StateKind::Axis)
        .unwrap();
    for turn in 0..3 {
        let parts = Shape::Parts(Arc::new(shape.clone()));
        r.set_shape(BlockId(first.0 + turn), parts).unwrap();
    }
    let c = BlockPos::new(5, 5, 5);
    let at = |d: &[i32; 3]| c.offset(d.map(Into::into));
    let mut blocks = vec![(c, BlockId(first.0 + own))];
    blocks.extend(shafts.iter().map(|(d, a)| (at(d), BlockId(first.0 + a))));
    blocks.extend(stones.iter().map(|d| (at(d), stone)));
    connection_mask(&world(&blocks), &r, c)
}

const FLOOR: [i32; 3] = [0, -1, 0];
const EAST: [i32; 3] = [1, 0, 0];
const WEST: [i32; 3] = [-1, 0, 0];

#[test]
fn a_shaft_only_reaches_along_its_own_axis() {
    let x = 0b000011;
    assert_eq!(mask_of(X, &[(EAST, X)], &[FLOOR]), x);
    assert_eq!(
        mask_of(X, &[(EAST, X), ([0, 0, 1], Z)], &[]),
        x,
        "旁边横着的轴不接"
    );
    assert_eq!(
        mask_of(Z, &[(EAST, X)], &[]),
        0b110000,
        "东边的轴不在自己的方向上"
    );
    assert_eq!(mask_of(X, &[], &[]), x, "单独一根也看得出方向");
}

#[test]
fn an_arm_stops_at_a_block_that_cannot_take_drive() {
    assert_eq!(
        mask_of(X, &[(WEST, X)], &[EAST]),
        0b000010,
        "只朝接得上的那头伸臂"
    );
    assert_eq!(
        mask_of(X, &[(EAST, Z)], &[]),
        0b000010,
        "横在前面的轴接不上"
    );
    assert_eq!(
        mask_of(X, &[], &[EAST, WEST]),
        0b000011,
        "两头都堵住时整根照画"
    );
}
