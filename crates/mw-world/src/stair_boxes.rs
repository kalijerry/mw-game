//! 楼梯八个直向变体及自动内外转角（左/右）的形状判定与碰撞盒子。

use crate::block::BlockRegistry;
use crate::coords::BlockPos;
use crate::state::{Aabb, StateKind, UNITS};
use crate::world::BlockAccess;

/// 楼梯按相邻楼梯自动计算的形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StairShape {
    /// 直向楼梯（默认）。
    Straight,
    /// 左内转角（保留后半及前左象限，仅前右留空）。
    InnerLeft,
    /// 右内转角（保留后半及前右象限，仅前左留空）。
    InnerRight,
    /// 左外转角（仅保留后左象限）。
    OuterLeft,
    /// 右外转角（仅保留后右象限）。
    OuterRight,
}

fn dir_of(facing: u8) -> [i32; 3] {
    match facing % 4 {
        0 => [0, 0, -1],
        1 => [1, 0, 0],
        2 => [0, 0, 1],
        _ => [-1, 0, 0],
    }
}

fn left_of(facing: u8) -> u8 {
    (facing + 3) % 4
}

fn right_of(facing: u8) -> u8 {
    (facing + 1) % 4
}

fn back_of(facing: u8) -> u8 {
    (facing + 2) % 4
}

fn stair_facing_at(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
    top: bool,
) -> Option<u8> {
    let id = world.block(pos)?;
    let st = registry.state(id)?;
    if st.kind == StateKind::Stairs && (st.index >= 4) == top {
        Some(st.index % 4)
    } else {
        None
    }
}

/// 根据周围同半层（同为正置或倒置）楼梯计算 `pos` 处楼梯的自动转角形态。
pub fn stair_shape(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> StairShape {
    let Some(id) = world.block(pos) else {
        return StairShape::Straight;
    };
    let Some(st) = registry.state(id).filter(|s| s.kind == StateKind::Stairs) else {
        return StairShape::Straight;
    };
    let (top, f) = (st.index >= 4, st.index % 4);
    let same = |dir: u8, want: u8| {
        stair_facing_at(world, registry, pos.offset(dir_of(dir)), top) == Some(want)
    };
    if let Some(back_f) = stair_facing_at(world, registry, pos.offset(dir_of(f)), top) {
        if back_f == left_of(f) && !same(right_of(f), f) {
            return StairShape::OuterLeft;
        }
        if back_f == right_of(f) && !same(left_of(f), f) {
            return StairShape::OuterRight;
        }
    }
    if let Some(front_f) = stair_facing_at(world, registry, pos.offset(dir_of(back_of(f))), top) {
        if front_f == left_of(f) && !same(left_of(f), f) {
            return StairShape::InnerLeft;
        }
        if front_f == right_of(f) && !same(right_of(f), f) {
            return StairShape::InnerRight;
        }
    }
    StairShape::Straight
}

/// 把相对 `(向高侧, 向右侧)` 布尔坐标映射到世界 XZ 象限的 1/32 盒子。
fn quadrant(facing: u8, high: bool, right: bool, ulo: u8, uhi: u8) -> Aabb {
    let (east, south) = match facing % 4 {
        0 => (right, !high),
        1 => (high, right),
        2 => (!right, high),
        _ => (!high, !right),
    };
    let (x0, x1) = if east { (16, UNITS) } else { (0, 16) };
    let (z0, z1) = if south { (16, UNITS) } else { (0, 16) };
    Aabb::new([x0, ulo, z0], [x1, uhi, z1])
}

/// 直向楼梯的默认两盒定义（`i` 为 0..=7）。
pub(crate) fn stair_boxes(i: u8) -> Vec<Aabb> {
    stair_boxes_for(i, StairShape::Straight)
}

/// 给定变体编号 `i`（0..=7）与形态 `shape`，返回互不重叠的楼梯碰撞/网格盒子。
pub fn stair_boxes_for(i: u8, shape: StairShape) -> Vec<Aabb> {
    let (top, facing) = (i >= 4, i % 4);
    let (lo, hi) = if top { (16, UNITS) } else { (0, 16) };
    let (ulo, uhi) = if top { (0, 16) } else { (16, UNITS) };
    let base = Aabb::new([0, lo, 0], [UNITS, hi, UNITS]);
    let step = match facing {
        0 => Aabb::new([0, ulo, 0], [UNITS, uhi, 16]),
        1 => Aabb::new([16, ulo, 0], [UNITS, uhi, UNITS]),
        2 => Aabb::new([0, ulo, 16], [UNITS, uhi, UNITS]),
        _ => Aabb::new([0, ulo, 0], [16, uhi, UNITS]),
    };
    match shape {
        StairShape::Straight => vec![base, step],
        StairShape::OuterLeft => vec![base, quadrant(facing, true, false, ulo, uhi)],
        StairShape::OuterRight => vec![base, quadrant(facing, true, true, ulo, uhi)],
        StairShape::InnerLeft => vec![base, step, quadrant(facing, false, false, ulo, uhi)],
        StairShape::InnerRight => vec![base, step, quadrant(facing, false, true, ulo, uhi)],
    }
}

/// 计算世界坐标 `pos` 处楼梯的实际盒子（自动识别内外转角）。非楼梯返回空。
pub fn stair_boxes_at(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Vec<Aabb> {
    let Some(id) = world.block(pos) else {
        return Vec::new();
    };
    let Some(st) = registry.state(id).filter(|s| s.kind == StateKind::Stairs) else {
        return Vec::new();
    };
    stair_boxes_for(st.index, stair_shape(world, registry, pos))
}

/// 若 `pos` 的邻格是实心非半透明盒子/楼梯方块且其面完全覆盖 `b` 的边界面，则返回 `true`。
pub(crate) fn box_covered_by_neighbor(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    nb_pos: BlockPos,
    nb: crate::block::BlockId,
    b: &Aabb,
    (a, ua, va, positive): (usize, usize, usize, bool),
) -> bool {
    let Some(def) = registry.def(nb).filter(|d| d.solid && !d.translucent) else {
        return false;
    };
    let is_stairs = def.state.is_some_and(|st| st.kind == StateKind::Stairs);
    let owned;
    let slice: &[Aabb] = if is_stairs {
        owned = stair_boxes_at(world, registry, nb_pos);
        &owned
    } else if let crate::state::Shape::Boxes(list) = &def.shape {
        list
    } else {
        return false;
    };
    slice.iter().any(|o| {
        let touch = if positive {
            o.min[a] == 0
        } else {
            o.max[a] == UNITS
        };
        touch
            && o.min[ua] <= b.min[ua]
            && o.max[ua] >= b.max[ua]
            && o.min[va] <= b.min[va]
            && o.max[va] >= b.max[va]
    })
}
