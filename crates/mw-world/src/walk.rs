//! 移动时的碰撞外形：实心方块不满一格的，按点选框那份盒子挡人（看到多大就挡多大）；
//! 栅栏和关着的栅栏门高一格半，开着的门让开，梯子可攀爬。
//! 占好几格的整机按 [`crate::hull`] 里的真实外形。
//!
//! 权威端不读资源包，用登记在 `network` 里的同一份盒子。

use crate::state::{Aabb, Shape, UNITS};
use crate::{BlockAccess, BlockPos, BlockRegistry};

/// 栅栏的挡人高度（1/32 格）：跳不过去。
const BARRIER: u8 = UNITS + UNITS / 2;

/// 挡人高度超过一格的方块：栅栏、关着的栅栏门与矮石墙。
pub fn is_barrier(name: &str) -> bool {
    crate::connectors::is_barrier_name(name)
}

/// 可以顺着爬的方块：脚手架、绳梯、木梯及各类藤蔓。
pub fn is_climbable(name: &str) -> bool {
    matches!(name, SCAFFOLD | "base:rope_ladder")
        || name == "base:ladder_wood"
        || name.starts_with("base:ladder_wood:")
        || is_vine(name)
}

/// 判断方块是否为脚手架。
pub fn is_scaffold(name: &str) -> bool {
    name == SCAFFOLD
}

/// 判断方块是否为可攀爬藤蔓（普通藤蔓、发光垂藤、垂藤、缠怨藤及其朝向变体）。
pub fn is_vine(name: &str) -> bool {
    let bare = name.split(':').take(2).collect::<Vec<_>>();
    let key = match bare.as_slice() {
        ["base", k] => *k,
        [k] => *k,
        _ => return false,
    };
    matches!(key, "vine" | "glow_vine" | "weeping_vine" | "twisting_vine")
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
    use super::{is_climbable, is_scaffold, is_vine};

    #[test]
    fn scaffold_ladders_and_all_vines_are_climbable() {
        for name in [
            "base:ladder_wood",
            "base:ladder_wood:north",
            "base:scaffold",
            "base:rope_ladder",
            "base:vine",
            "base:vine:east",
            "base:glow_vine",
            "base:weeping_vine",
            "base:weeping_vine:tip",
            "base:twisting_vine",
            "base:twisting_vine:plant",
        ] {
            assert!(is_climbable(name), "{name}");
        }
        assert!(is_scaffold("base:scaffold"));
        assert!(!is_scaffold("base:rope_ladder"));
        assert!(is_vine("base:glow_vine"));
        assert!(is_vine("base:twisting_vine"));
        assert!(!is_vine("base:ladder_wood"));
        assert!(!is_climbable("base:rope_bridge"));
        assert!(!is_climbable("base:vine_sap"));
    }
}
