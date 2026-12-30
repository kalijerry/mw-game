//! 整机的真实外形：每一格里有哪些盒子挡身体、哪些盒子能顺着爬。
//!
//! 整机占的格子由 [`crate::body`] 管，这里只管格子里面。罐体、平台、护栏按盒子拼出来，
//! 空着的地方人能走、准星能穿过去。盒子只存朝北的一份，别的朝向读的时候再转。
//! 没有外形的整机照旧每格都是实心。

use std::collections::BTreeMap;
use std::sync::Arc;

use mw_coord::delta3;

use crate::block::{BlockId, BlockRegistry};
use crate::body::{home_of, turned};
use crate::coords::BlockPos;
use crate::state::{Aabb, UNITS};
use crate::world::BlockAccess;

/// 一格里的盒子，单位 1/32 格。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HullCell {
    /// 挡身体的盒子，梯子也在内。
    pub solid: Vec<Aabb>,
    /// 其中能爬的盒子。
    pub climb: Vec<Aabb>,
    /// 会动的部件停着时的盒子：准星点得中、挡视线，不挡身体。
    pub moving: Vec<Aabb>,
}

/// 一台整机的紧凑外形存储：坐标排好序，三类盒子连续存放在同一片切片里，省去树节点和逐格向量开销。
#[derive(Debug, PartialEq, Eq)]
struct HullData {
    keys: Box<[[i32; 3]]>,
    /// 各格在 `boxes` 里的分段边界：`[solid_start, climb_start, moving_start, end]`。
    spans: Box<[[u32; 4]]>,
    boxes: Box<[Aabb]>,
}

/// 一台整机的外形，格子按朝北时相对主格的偏移记。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hull {
    data: Arc<HullData>,
    turn: u8,
}

impl Hull {
    /// 朝北的外形。没列出的格子是空的。
    pub fn new(cells: BTreeMap<[i32; 3], HullCell>) -> Self {
        let total: usize = cells
            .values()
            .map(|c| c.solid.len() + c.climb.len() + c.moving.len())
            .sum();
        let mut keys = Vec::with_capacity(cells.len());
        let mut spans = Vec::with_capacity(cells.len());
        let mut boxes = Vec::with_capacity(total);
        for (at, cell) in cells {
            let s0 = boxes.len() as u32;
            boxes.extend(cell.solid);
            let s1 = boxes.len() as u32;
            boxes.extend(cell.climb);
            let s2 = boxes.len() as u32;
            boxes.extend(cell.moving);
            let s3 = boxes.len() as u32;
            keys.push(at);
            spans.push([s0, s1, s2, s3]);
        }
        Self {
            data: Arc::new(HullData {
                keys: keys.into_boxed_slice(),
                spans: spans.into_boxed_slice(),
                boxes: boxes.into_boxed_slice(),
            }),
            turn: 0,
        }
    }

    /// 同一外形转到第 `turn` 个朝向（0 北、1 东、2 南、3 西）。
    pub fn facing(&self, turn: u8) -> Self {
        Self {
            data: self.data.clone(),
            turn: turn % 4,
        }
    }

    /// 偏移 `at`（世界方向）那一格挡身体的盒子。
    pub fn solid(&self, at: [i32; 3]) -> Vec<Aabb> {
        self.read(at, 0)
    }

    /// 偏移 `at`（世界方向）那一格能爬的盒子。
    pub fn climb(&self, at: [i32; 3]) -> Vec<Aabb> {
        self.read(at, 1)
    }

    /// 偏移 `at`（世界方向）那一格准星点得中的盒子：挡身体的加上会动的。
    pub fn seen(&self, at: [i32; 3]) -> Vec<Aabb> {
        let mut boxes = self.solid(at);
        boxes.extend(self.read(at, 2));
        boxes
    }

    fn read(&self, at: [i32; 3], slot: usize) -> Vec<Aabb> {
        let Ok(idx) = self.data.keys.binary_search(&turned(at, 4 - self.turn)) else {
            return Vec::new();
        };
        let span = self.data.spans[idx];
        let boxes = &self.data.boxes[span[slot] as usize..span[slot + 1] as usize];
        boxes.iter().map(|b| turned_box(*b, self.turn)).collect()
    }
}

/// 把朝北的格内盒子转到第 `turn` 个朝向，绕格子中心转。
fn turned_box(b: Aabb, turn: u8) -> Aabb {
    let ([x0, y0, z0], [x1, y1, z1]) = (b.min, b.max);
    let f = |v: u8| UNITS - v;
    match turn {
        0 => b,
        1 => Aabb::new([f(z1), y0, x0], [f(z0), y1, x1]),
        2 => Aabb::new([f(x1), y0, f(z1)], [f(x0), y1, f(z0)]),
        _ => Aabb::new([z0, y0, f(x1)], [z1, y1, f(x0)]),
    }
}

/// 登记了外形的整机占着 `pos` 时，返回外形和这一格相对主格的偏移。
fn worn<'r>(
    world: &dyn BlockAccess,
    registry: &'r dyn BlockRegistry,
    pos: BlockPos,
) -> Option<(&'r Hull, [i32; 3])> {
    registry.body(world.block(pos)?)?;
    let (home, block): (BlockPos, BlockId) = home_of(world, registry, pos)?;
    let hull = registry.def(block)?.hull.as_ref()?;
    Some((
        hull,
        delta3([pos.x, pos.y, pos.z], [home.x, home.y, home.z]),
    ))
}

/// `pos` 属于有外形的整机时，这一格里挡身体的盒子，可能一个也没有。
/// 其他方块返回 `None`。
pub fn hull_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    worn(world, registry, pos).map(|(hull, at)| hull.solid(at))
}

/// `pos` 属于有外形的整机时，这一格里的东西从格底往上挡到多高，毫米；空着是 0。
/// 其他方块返回 `None`。给只按格认路的生物用。
pub fn hull_top_mm(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<i32> {
    let boxes = hull_boxes(world, registry, pos)?;
    let top = boxes.iter().map(|b| b.max[1]).max().unwrap_or(0);
    Some(i32::from(top) * 1_000 / i32::from(UNITS))
}

/// 同 [`hull_boxes`]，再加上会动的部件，点选和视线用。
pub(crate) fn hull_seen(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Vec<Aabb>> {
    worn(world, registry, pos).map(|(hull, at)| hull.seen(at))
}

/// `pos` 这一格里属于整机梯子的盒子，没有就是空的。
pub fn climb_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Vec<Aabb> {
    worn(world, registry, pos).map_or_else(Vec::new, |(hull, at)| hull.climb(at))
}
