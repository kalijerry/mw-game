//! 后期地形 17 个 [`mw_worldgen::LateBlocks`] 方块的真实 [`BlockDef`] 属性构建。
//!
//! 仅决定方块物理与光效属性，不改变 [`crate::late::LATE`] 的任何注册顺序与编号。

use mw_world::{Aabb, BlockDef, Shape};

/// 洞苔微弱自发光色调。
const MOSS_GLOW: [u8; 3] = [0x72, 0xC8, 0x88];
/// 发光菇自发光色调。
const MUSHROOM_GLOW: [u8; 3] = [0x9A, 0xFF, 0x9C];
/// 洞晶冷青自发光色调。
const CRYSTAL_GLOW: [u8; 3] = [0x66, 0xEE, 0xFF];

/// 溶洞石笋与钟乳石的居中窄柱碰撞/绘制盒（12/32 × 32/32 × 12/32 格）。
fn narrow_column_shape() -> Shape {
    Shape::Boxes([Aabb::new([10, 0, 10], [22, 32, 22])].into())
}

/// 构造非实心、不遮挡、随风摆动、需支撑且瞬间破坏的水岸/林地植被定义。
fn flora_def(id: &str) -> BlockDef {
    let mut def = BlockDef::solid(id, 0);
    def.solid = false;
    def.opaque = false;
    def.needs_support = true;
    def.waving = true;
    def.break_ms = 0;
    def
}

/// 按不含命名空间的方块短名构造真实属性定义；其余名称保持实心整格默认定义。
pub(crate) fn build_def(name: &str, id: &str) -> BlockDef {
    match name {
        "flora_cattail" | "flora_kelp" | "flora_leaf_pile" | "flora_water_lily"
        | "flora_water_weed" => {
            let mut def = flora_def(id);
            def.stacks = name == "flora_kelp";
            def
        }
        "cave_moss" => {
            let mut def = BlockDef::solid(id, 0);
            def.emission = 2;
            def.emission_color = MOSS_GLOW;
            def
        }
        "glow_mushroom" => {
            let mut def = BlockDef::solid(id, 0);
            def.solid = false;
            def.opaque = false;
            def.needs_support = true;
            def.emission = 4;
            def.emission_color = MUSHROOM_GLOW;
            def
        }
        "cave_crystal" => {
            let mut def = BlockDef::solid(id, 0);
            def.solid = false;
            def.opaque = false;
            def.needs_support = true;
            def.emission = 6;
            def.emission_color = CRYSTAL_GLOW;
            def
        }
        "stalagmite" | "stalactite" => {
            let mut def = BlockDef::solid(id, 0);
            def.opaque = false;
            def.shape = narrow_column_shape();
            def
        }
        _ => BlockDef::solid(id, 0),
    }
}
