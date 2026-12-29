//! 叠加标记的空间范围查询、命中拾取与状态徽标投影。
//! 保持 `mw-map` 零玩法包依赖，全部世界坐标使用 64 位 [`Coord`]。

use crate::{OverlayMarker, Viewport};
use mw_coord::Coord;

/// 叠加标记的通用开采/使用状态（由宿主单向投影）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerStatus {
    /// 待开采或未启用。
    Pending,
    /// 已开采或启用中。
    Active,
    /// 已枯竭或已失效。
    Depleted,
}

/// 面向世界地图与小地图绘制的叠加标记徽标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerBadge {
    /// 原始只读叠加标记。
    pub marker: OverlayMarker,
    /// 图标标识（如 `"ore:tin"`、`"fluid:oil"`）。
    pub icon: String,
    /// 状态指示。
    pub status: MarkerStatus,
    /// 水平覆盖半径（方块单位）。
    pub radius: u32,
    /// 是否处于筛选高亮态。
    pub highlighted: bool,
    /// 是否处于筛选淡化态。
    pub dimmed: bool,
}

impl MarkerBadge {
    /// 构造一个叠加标记徽标。
    pub fn new(
        marker: OverlayMarker,
        icon: impl Into<String>,
        status: MarkerStatus,
        radius: u32,
    ) -> Self {
        Self {
            marker,
            icon: icon.into(),
            status,
            radius,
            highlighted: false,
            dimmed: false,
        }
    }
}

/// 世界水平面矩形边界（闭区间，64 位 `Coord`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapBounds {
    /// X 下界（含）。
    pub min_x: Coord,
    /// X 上界（含）。
    pub max_x: Coord,
    /// Z 下界（含）。
    pub min_z: Coord,
    /// Z 上界（含）。
    pub max_z: Coord,
}

impl MapBounds {
    /// 由任意两个水平角点构造规范化边界。
    pub const fn from_corners(a: [Coord; 2], b: [Coord; 2]) -> Self {
        let (min_x, max_x) = if a[0] <= b[0] {
            (a[0], b[0])
        } else {
            (b[0], a[0])
        };
        let (min_z, max_z) = if a[1] <= b[1] {
            (a[1], b[1])
        } else {
            (b[1], a[1])
        };
        Self {
            min_x,
            max_x,
            min_z,
            max_z,
        }
    }

    /// 由地图视口推算当前可见的世界矩形边界（向下/向上取整）。
    pub fn from_viewport(vp: &Viewport) -> Self {
        let (x0, z0) = vp.to_world(0.0, 0.0);
        let (x1, z1) = vp.to_world(vp.size.0 as f32, vp.size.1 as f32);
        Self::from_corners(
            [x0.floor() as Coord, z0.floor() as Coord],
            [x1.ceil() as Coord, z1.ceil() as Coord],
        )
    }

    /// 判断点 `(x, z)` 是否落在边界内。
    pub const fn contains(&self, x: Coord, z: Coord) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    /// 判断边界是否与圆心 `(cx, cz)`、半径 `radius` 的水平圆相交。
    pub fn intersects_circle(&self, cx: Coord, cz: Coord, radius: u32) -> bool {
        let clamped_x = cx.clamp(self.min_x, self.max_x);
        let clamped_z = cz.clamp(self.min_z, self.max_z);
        let dx = u128::from(cx.abs_diff(clamped_x));
        let dz = u128::from(cz.abs_diff(clamped_z));
        let r = u128::from(radius);
        dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz)) <= r.saturating_mul(r)
    }
}

fn dist_sq_128(ax: Coord, az: Coord, bx: Coord, bz: Coord) -> u128 {
    let dx = u128::from(ax.abs_diff(bx));
    let dz = u128::from(az.abs_diff(bz));
    dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz))
}

/// 筛选出落在给定世界矩形内的所有只读标记。
pub fn query_markers_in_bounds(
    markers: &[OverlayMarker],
    bounds: MapBounds,
) -> Vec<&OverlayMarker> {
    markers
        .iter()
        .filter(|m| bounds.contains(m.pos[0], m.pos[2]))
        .collect()
}

/// 筛选出与给定世界矩形相交（含覆盖半径）的所有标记徽标。
pub fn query_badges_in_bounds(badges: &[MarkerBadge], bounds: MapBounds) -> Vec<&MarkerBadge> {
    badges
        .iter()
        .filter(|b| bounds.intersects_circle(b.marker.pos[0], b.marker.pos[2], b.radius))
        .collect()
}

/// 在给定命中半径内拾取距离点击点最近的标记（同距取索引最小者）。
pub fn pick_marker_at(
    markers: &[OverlayMarker],
    world_x: Coord,
    world_z: Coord,
    hit_radius: u32,
) -> Option<(usize, &OverlayMarker)> {
    let max_sq = u128::from(hit_radius).saturating_mul(u128::from(hit_radius));
    markers
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let d2 = dist_sq_128(world_x, world_z, m.pos[0], m.pos[2]);
            (d2 <= max_sq).then_some((d2, i, m))
        })
        .min_by_key(|(d2, i, _)| (*d2, *i))
        .map(|(_, i, m)| (i, m))
}

/// 拾取距离点击点最近的标记徽标（允许点击节点自身覆盖半径或 `hit_radius` 内区域）。
pub fn pick_badge_at(
    badges: &[MarkerBadge],
    world_x: Coord,
    world_z: Coord,
    hit_radius: u32,
) -> Option<(usize, &MarkerBadge)> {
    badges
        .iter()
        .enumerate()
        .filter_map(|(i, b)| {
            let r = u128::from(b.radius.max(hit_radius));
            let d2 = dist_sq_128(world_x, world_z, b.marker.pos[0], b.marker.pos[2]);
            (d2 <= r.saturating_mul(r)).then_some((d2, i, b))
        })
        .min_by_key(|(d2, i, _)| (*d2, *i))
        .map(|(_, i, b)| (i, b))
}

/// 将 64 位方块坐标投影到视口像素坐标；落在视口外则返回 `None`。
pub fn project_to_viewport(vp: &Viewport, pos: [Coord; 3]) -> Option<(f32, f32)> {
    let (px, py) = vp.to_pixel(pos[0] as f64, pos[2] as f64);
    vp.contains(px, py).then_some((px, py))
}
