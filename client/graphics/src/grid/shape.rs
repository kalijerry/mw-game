//! 不是整格的方块在网格里的样子：台阶、半砖、栅栏、管道、机器。几个盒子各带六面贴图，
//! 连接臂另外记着朝哪个方向，那边连上了才算。

use super::{occupied, Material, CELLS, LAMP_ONLY, LEAFY, MATERIALS};

/// 透明玻璃沿用镂空材质。只有镂空格子解释这一位，盒子仍按连接臂处理。
pub const LAMP_GLASS: u32 = 1 << 28;
/// 有火苗的非整格光源。只供局部灯影读取。
pub const LAMP_FLAME: u32 = 1 << 29;

pub(super) fn summary_with_lamps(cells: &[u32; CELLS]) -> (i32, u64, bool) {
    let mut filled = 0;
    let mut mask = 0u64;
    let mut detail = false;
    for (i, &cell) in cells.iter().enumerate().filter(|(_, &c)| occupied(c)) {
        // SHAPED 与灯具均有 LAMP_ONLY 位，普通叶片不需要灯影的第二次查询。
        detail |= cell & LAMP_ONLY != 0 || cell & (LEAFY | LAMP_GLASS) == (LEAFY | LAMP_GLASS);
        let (x, z, y) = (i % 16, i / 16 % 16, i / 256);
        filled += 1;
        mask |= 1 << (x / 4 + z / 4 * 4 + y / 4 * 16);
    }
    (filled, mask, detail)
}

/// 一种形状最多几个盒子，多的不要。和着色器里的 `SHAPE_BOXES` 一致。
pub const SHAPE_BOXES: usize = 16;

/// 形状的一个盒子，坐标单位是 1/32 格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeBox {
    /// 三个方向的下界，0 到 31。
    pub min: [u8; 3],
    /// 三个方向的上界，1 到 32，都大于下界。
    pub max: [u8; 3],
    /// 六个面的贴图，顺序同 [`Material::tiles`]。
    pub tiles: [u16; 6],
    /// 朝第几个面的方向连上时才有；`None` 一直都有。
    pub arm: Option<u8>,
}

impl ShapeBox {
    /// 第一个字：0–14 位下界，15–29 位上界减一；后三个字每个放一对面的贴图。
    /// 贴图编号不到 4096，第二个字的 12–14 位放连接方向加一。
    fn packed(self) -> [u32; 4] {
        let five = |v: [u8; 3]| (0..3).fold(0, |all, i| all | u32::from(v[i].min(31)) << (5 * i));
        let bounds = five(self.min) | five(self.max.map(|v| v.saturating_sub(1))) << 15;
        let tile = |i: usize| u32::from(self.tiles[i] & 0xfff);
        let pair = |i: usize| tile(i) | tile(i + 1) << 16;
        let arm = self.arm.map_or(0, |a| u32::from(a % 6) + 1);
        [bounds, pair(0) | arm << 12, pair(2), pair(4)]
    }
}

/// 整张材质表：前面每种材质一项，盒子接在后面，材质里记着自己的盒子从哪一项开始、有几个。
/// 放不下的形状没有盒子，当空气。
pub(super) fn pack(
    materials: &[Material],
    shapes: &[Vec<ShapeBox>],
    out: &mut Vec<[u32; 4]>,
    places: &mut Vec<u32>,
) {
    let kept = &materials[..materials.len().min(MATERIALS)];
    out.clear();
    out.extend(kept.iter().map(|m| m.packed()));
    places.clear();
    places.reserve(shapes.len());
    for boxes in shapes {
        let boxes = &boxes[..boxes.len().min(SHAPE_BOXES)];
        let fits = out.len() + boxes.len() <= MATERIALS;
        let count = if fits { boxes.len() } else { 0 };
        // 盒子数为 0 时起点没人看，取余只为不溢出。
        places.push((out.len() % MATERIALS) as u32 | (count as u32) << 16);
        out.extend(boxes[..count].iter().map(|b| b.packed()));
    }
    let frames = out.len();
    for (id, material) in kept.iter().enumerate() {
        let Some(shape) = material.shape else {
            continue;
        };
        let place = places.get(usize::from(shape)).copied().unwrap_or(0);
        if material.lamp.is_none() {
            out[id][1..].copy_from_slice(&[place, 0, 0]);
        } else if place >> 16 != 0 && out.len() < MATERIALS && out.len() - frames < 255 {
            // 零号空格的末字指向灯框目录；灯色未用的高字节从 1 编号。
            // 目录满时仍用原有两个反射盒中的暗部，不占用额外绑定。
            out[0][3] = frames as u32;
            let key = (out.len() - frames + 1) as u32;
            out[id][3] |= key << 24;
            out.push([0, place, 0, 0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(materials: &[Material], shapes: &[Vec<ShapeBox>]) -> Vec<[u32; 4]> {
        let mut out = Vec::new();
        pack(materials, shapes, &mut out, &mut Vec::new());
        out
    }

    const SLAB: ShapeBox = ShapeBox {
        min: [0; 3],
        max: [32, 16, 32],
        tiles: [1, 2, 3, 4, 5, 6],
        arm: None,
    };

    #[test]
    fn boxes_follow_the_materials_and_are_found_from_them() {
        let shaped = Material {
            shape: Some(1),
            ..Default::default()
        };
        let arm = ShapeBox {
            arm: Some(5),
            ..SLAB
        };
        let table = table(
            &[Material::default(), shaped],
            &[vec![SLAB], vec![SLAB, arm]],
        );
        assert_eq!(table.len(), 2 + 3);
        assert_eq!(table[1][1], 3 | 2 << 16);
        assert_eq!(table[3][0], 31 << 15 | 15 << 20 | 31 << 25);
        assert_eq!(table[3][1], 1 | 2 << 16);
        assert_eq!(table[4][1], 1 | 6 << 12 | 2 << 16);
    }

    #[test]
    fn light_and_metal_share_a_byte() {
        let both = Material {
            albedo: [1, 2, 3],
            emission: 20,
            metal: 9,
            ..Default::default()
        };
        assert_eq!(both.packed()[0].to_le_bytes(), [1, 2, 3, 0x9f]);
    }

    #[test]
    fn a_shape_that_does_not_fit_has_no_boxes() {
        let mut materials = vec![Material::default(); MATERIALS];
        materials[7].shape = Some(0);
        let table = table(&materials, &[vec![SLAB]]);
        assert_eq!(table.len(), MATERIALS);
        assert_eq!(table[7][1] >> 16, 0);
    }
}
