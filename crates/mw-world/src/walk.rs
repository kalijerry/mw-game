//! 移动时的碰撞外形：实心方块不满一格的，按点选框那份盒子挡人（看到多大就挡多大）；
//! 栅栏和关着的栅栏门高一格半，开着的门让开，梯子可攀爬。
//! 占好几格的整机按 [`crate::hull`] 里的真实外形。
//!
//! 权威端不读资源包，用登记在 `network` 里的同一份盒子。

use crate::state::{Aabb, Shape, UNITS};
use crate::{BlockAccess, BlockPos, BlockRegistry};

/// 栅栏的挡人高度（1/32 格）：跳不过去。
const BARRIER: u8 = UNITS + UNITS / 2;

/// 挡人高度超过一格的方块：栅栏与关着的栅栏门。
pub fn is_barrier(name: &str) -> bool {
    name.starts_with("base:fence_") && !name.ends_with("_open")
}

/// 可以顺着爬的方块。
pub fn is_climbable(name: &str) -> bool {
    matches!(name, SCAFFOLD | "base:rope_ladder")
        || name == "base:ladder_wood"
        || name.starts_with("base:ladder_wood:")
}

/// 脚手架：不挡身体，从里面爬上爬下。
const SCAFFOLD: &str = "base:scaffold";

/// 把挡人盒子拉到栅栏高度。
pub fn raise_barrier(b: Aabb) -> Aabb {
    Aabb::new([b.min[0], 0, b.min[2]], [b.max[0], BARRIER, b.max[2]])
}

/// 关着按薄板挡人、开着完全让开的开合件。开着时门板贴边或收起，一律不挡。
const THIN_DOORS: [&str; 9] = [
    "base:door_wood",
    "base:door_steel",
    "base:hatch_steel",
    "base:door_bars",
    "base:door_sliding",
    "base:door_shutter",
    "base:cleanroom_door",
    "base:air_shower",
    "base:fence_gate_steel",
];

/// `pos` 处挡身体的盒子。`None` 表示按整格处理（含空气、液体与未加载）。
pub fn walk_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    let id = world.block(pos)?;
    let def = registry.def(id).filter(|d| d.solid)?;
    if let Some(boxes) = crate::hull::hull_boxes(world, registry, pos) {
        return Some(boxes);
    }
    let open_door = def
        .name
        .strip_suffix("_open")
        .is_some_and(|n| THIN_DOORS.contains(&n));
    if open_door || def.name == SCAFFOLD {
        return Some(Vec::new());
    }
    if matches!(def.shape, Shape::Full) {
        return None;
    }
    let boxes = crate::selection_boxes(world, registry, pos)?;
    Some(match is_barrier(&def.name) {
        true => boxes.into_iter().map(raise_barrier).collect(),
        false => boxes,
    })
}

#[cfg(test)]
mod tests {
    use super::is_climbable;

    #[test]
    fn scaffold_and_rope_ladder_are_climbable() {
        for name in ["base:ladder_wood", "base:scaffold", "base:rope_ladder"] {
            assert!(is_climbable(name), "{name}");
        }
        assert!(!is_climbable("base:rope_bridge"));
    }
}
