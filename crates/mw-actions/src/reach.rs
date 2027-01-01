//! 触达距离与视线：以权威眼位为准，射线复用 `mw-player`。
//!
//! 眼位按双精度算，离原点多远判定都一样；传单精度进来的先转成双精度。

use glam::{DVec3, Vec3};
use mw_mod_terrain::TerrainRead;
use mw_player::{raycast, CellVec, Medium, PlayerConfig, VoxelView};
use mw_runtime::action::Reject;
use mw_world::state::Aabb;
use mw_world::Coord;

/// 拾取的触达距离，米。
pub const PICKUP_REACH: f32 = 2.5;

/// 方块操作的触达距离，米，取 `mw-player` 的交互距离。
pub fn block_reach() -> f32 {
    PlayerConfig::default().reach
}

/// 权威位置比玩家本机晚到，跳着、走着挖时眼位差得出几十厘米；方块动作的距离多让这么多，
/// 本机准星能点到的不会被服务端说“太远”。本机的准星距离不加它。
pub const POSE_LAG: f32 = 1.0;

/// 视线目标的含义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// 目标是被作用的实心方块，射线首个命中必须就是它。
    Block,
    /// 目标是要放入的空格，射线首个命中的方块必须与它相邻（贴面）。
    Place,
}

/// 吸收射线表面命中与眼高加减往返之间的极小 `f32` 舍入误差。
const REACH_EPS: f32 = 1e-3;

/// 眼位到目标格立方体 `[pos, pos + 1]` 最近点的距离不超过触达距离（含极小浮点余量）。
pub fn check_reach<P: Into<f64>>(
    eye: [P; 3],
    target: [Coord; 3],
    limit: f32,
) -> Result<(), Reject> {
    let eye = DVec3::from_array(eye.map(Into::into));
    if !eye.is_finite() || !limit.is_finite() || limit < 0.0 {
        return Err(Reject::OutOfReach);
    }
    let lo = CellVec::from_array(target).as_dvec3();
    let nearest = eye.clamp(lo, lo + DVec3::ONE);
    let d = (nearest - eye).length();
    if d.is_finite() && d <= f64::from(limit + REACH_EPS) {
        Ok(())
    } else {
        Err(Reject::OutOfReach)
    }
}

/// 拾取：权威位置到掉落位置的距离不超过 [`PICKUP_REACH`]。
pub fn check_pickup(player: [f64; 3], drop: [f64; 3]) -> Result<(), Reject> {
    check_within(player, drop, PICKUP_REACH)
}

/// 同 [`check_pickup`]，半径另给。
pub(crate) fn check_within(player: [f64; 3], drop: [f64; 3], reach: f32) -> Result<(), Reject> {
    let d = (DVec3::from_array(drop) - DVec3::from_array(player)).length();
    if d.is_finite() && d <= f64::from(reach) {
        Ok(())
    } else {
        Err(Reject::OutOfReach)
    }
}

/// 一格里挡视线的盒子；空表示不挡。
pub type SightBoxes<'a> = dyn Fn([Coord; 3]) -> Vec<Aabb> + 'a;

struct Shaped<'a, 'b>(&'a SightBoxes<'b>);

impl VoxelView for Shaped<'_, '_> {
    fn medium(&self, cell: CellVec) -> Medium {
        if (self.0)(cell.to_array()).is_empty() {
            Medium::Air
        } else {
            Medium::Solid
        }
    }

    fn selection_boxes(&self, cell: CellVec) -> Option<Vec<mw_player::Aabb>> {
        let boxes = (self.0)(cell.to_array());
        if boxes == [Aabb::FULL] {
            return None;
        }
        let local = |b: Aabb| {
            let (min, max) = b.to_f32();
            mw_player::Aabb {
                min: Vec3::from(min).as_dvec3(),
                max: Vec3::from(max).as_dvec3(),
            }
        };
        Some(boxes.into_iter().map(local).collect())
    }
}

/// 地形上的视线遮挡：按实际形状；`aimed` 里可点选的格按整格算，被点的薄方块和非实心植物总能被射线碰到。
pub fn terrain_sight<'a>(
    terrain: &'a dyn TerrainRead,
    aimed: &'a [[Coord; 3]],
) -> impl Fn([Coord; 3]) -> Vec<Aabb> + 'a {
    move |p| {
        if aimed.contains(&p) && terrain.selectable(p) {
            vec![Aabb::FULL]
        } else {
            terrain.sight_boxes(p)
        }
    }
}

/// 目标格内的采样点：中心，再加六个面心和八个角（向内收 0.1）。
///
/// 只射向方块中心时，平地上较远的合法目标会被前面的地面方块挡住，
/// 所以任一采样点的射线首个命中符合要求就算通过。
fn samples(target: [Coord; 3]) -> impl Iterator<Item = DVec3> {
    let base = CellVec::from_array(target).as_dvec3();
    // 保持原来的采样次序。常见的第一条射线命中时不构造余下十四个点，也不分配堆内存。
    const OFFSETS: [[f32; 3]; 15] = [
        [0.5, 0.5, 0.5],
        [0.1, 0.5, 0.5],
        [0.9, 0.5, 0.5],
        [0.5, 0.1, 0.5],
        [0.5, 0.9, 0.5],
        [0.5, 0.5, 0.1],
        [0.5, 0.5, 0.9],
        [0.1, 0.1, 0.1],
        [0.1, 0.1, 0.9],
        [0.1, 0.9, 0.1],
        [0.1, 0.9, 0.9],
        [0.9, 0.1, 0.1],
        [0.9, 0.1, 0.9],
        [0.9, 0.9, 0.1],
        [0.9, 0.9, 0.9],
    ];
    OFFSETS
        .iter()
        .map(move |&p| base + Vec3::from_array(p).as_dvec3())
}

/// 细粒度面边界采样网格：全部严格落在目标格 `[0.01, 0.99]^3` 内。
const EDGE_GRID: [f32; 5] = [0.01, 0.25, 0.5, 0.75, 0.99];

/// 细粒度面边界采样点，仅在 15 点粗采样全部未命中时兜底。
///
/// `Sight::Block` 仅取朝向眼位的 1–3 个正面；`Sight::Place` 取背向眼位、
/// 朝向相邻支撑方块的面，以覆盖狭缝或距边缘不足 `0.1` 的可见窄条。
fn edge_samples(origin: DVec3, target: [Coord; 3], mode: Sight) -> impl Iterator<Item = DVec3> {
    let lo = CellVec::from_array(target).as_dvec3();
    let faces = (0..3).flat_map(move |axis| {
        let (emit_lo, emit_hi) = match mode {
            Sight::Block => (origin[axis] < lo[axis], origin[axis] > lo[axis] + 1.0),
            Sight::Place => (origin[axis] >= lo[axis], origin[axis] <= lo[axis] + 1.0),
        };
        [(emit_lo, 0.01_f32), (emit_hi, 0.99_f32)]
            .into_iter()
            .filter_map(move |(emit, coord)| emit.then_some((axis, coord)))
    });
    faces.flat_map(move |(axis, coord)| {
        let u_axis = (axis + 1) % 3;
        let v_axis = (axis + 2) % 3;
        EDGE_GRID.into_iter().flat_map(move |u| {
            EDGE_GRID.into_iter().map(move |v| {
                let mut off = [0.0_f32; 3];
                off[axis] = coord;
                off[u_axis] = u;
                off[v_axis] = v;
                lo + Vec3::from_array(off).as_dvec3()
            })
        })
    })
}

/// 视线：从眼位沿射线走 `solid`，首个命中符合 `mode` 才通过，否则 `NoLineOfSight`。
/// 先尝试目标格内的 15 个粗采样点，全部失败后再兜底细粒度面边界采样（放置再加一格余量）；
/// 先过 [`check_reach`] 再调用。
pub fn check_sight<P: Into<f64>>(
    eye: [P; 3],
    target: [Coord; 3],
    mode: Sight,
    solid: &dyn Fn([Coord; 3]) -> bool,
) -> Result<(), Reject> {
    let full = |p| {
        if solid(p) {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_sight_shaped(eye, target, mode, &full)
}

/// 从眼位到任意一点之间有没有遮挡；打生物这类目标不是格子的动作用。
pub fn clear_line(eye: [f64; 3], point: [f64; 3], boxes: &SightBoxes<'_>) -> bool {
    let origin = DVec3::from_array(eye);
    let to = (DVec3::from_array(point) - origin).as_vec3();
    raycast(&Shaped(boxes), origin, to, to.length()).is_none()
}

/// 同 [`check_sight`]，遮挡物按给出的盒子算。
pub fn check_sight_shaped<P: Into<f64>>(
    eye: [P; 3],
    target: [Coord; 3],
    mode: Sight,
    boxes: &SightBoxes<'_>,
) -> Result<(), Reject> {
    let origin = DVec3::from_array(eye.map(Into::into));
    // 放置时被点的实心方块在目标之后，射线要多走一格。
    let slack = match mode {
        Sight::Block => 1e-3,
        Sight::Place => 1.75,
    };
    let hits = |point: DVec3| {
        let to = (point - origin).as_vec3();
        let hit = raycast(&Shaped(boxes), origin, to, to.length() + slack);
        hit.is_some_and(|h| match mode {
            Sight::Block => h.cell.to_array() == target,
            Sight::Place => h.cell.to_array() != target && h.adjacent().to_array() == target,
        })
    };
    if samples(target).any(hits) || edge_samples(origin, target, mode).any(hits) {
        Ok(())
    } else {
        Err(Reject::NoLineOfSight)
    }
}

/// 触达加视线，一次核对。
pub fn check_aim<P: Into<f64> + Copy>(
    eye: [P; 3],
    target: [Coord; 3],
    mode: Sight,
    solid: &dyn Fn([Coord; 3]) -> bool,
) -> Result<(), Reject> {
    check_reach(eye, target, block_reach())?;
    check_sight(eye, target, mode, solid)
}

/// 同 [`check_aim`]，遮挡物按给出的盒子算。
pub fn check_aim_shaped<P: Into<f64> + Copy>(
    eye: [P; 3],
    target: [Coord; 3],
    mode: Sight,
    boxes: &SightBoxes<'_>,
) -> Result<(), Reject> {
    check_aim_within(block_reach(), eye, target, mode, boxes)
}

/// 同 [`check_aim_shaped`]，触达距离按调用方给出（戴了加距离饰品的玩家更远）。
pub fn check_aim_within<P: Into<f64> + Copy>(
    reach: f32,
    eye: [P; 3],
    target: [Coord; 3],
    mode: Sight,
    boxes: &SightBoxes<'_>,
) -> Result<(), Reject> {
    check_reach(eye, target, reach)?;
    check_sight_shaped(eye, target, mode, boxes)
}
