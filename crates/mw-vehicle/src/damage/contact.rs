//! 撞击接触面单元格检索、材料耐撞度、轮轴加固与静止自重支撑扣除。
use crate::cell::{Cell3, Part, DIRS};
use crate::craft::CraftId;
use crate::damage::Scene;
use crate::grid::{mid, Grid};
use crate::skin::point;
use rapier3d::prelude::{ColliderHandle, Pose, Vector};

/// 车轮两格以内的格子耐撞多少倍：轻轻一碰就掉轮子的话，车会一头栽在地上，看着像没有重力。
/// 消除棱边幽灵提前减速后，凸出翼子板直撞翼尖的真实单点峰值略高，取 13.0 保住轮轴。
const AXLE: f32 = 13.0;
/// 至少这么结实的才撑得住车轮，玻璃和布照旧一碰就碎。
const FIRM: f32 = 40.0;
/// 一次接触最多查这么大的范围，格。
const SPAN: i32 = 48;
/// 静止自重扣除安全余量，吸收平停或微起伏时的求解器单步法向波动。
const REST_MARGIN: f32 = 1.5;

/// 接触的一方：载具或地形。
pub(super) struct Side {
    pub craft: Option<CraftId>,
    pub place: Pose,
}

impl Side {
    pub fn new(s: &Scene, h: ColliderHandle, place: Pose) -> Self {
        Self {
            craft: s.owners.get(&h).copied(),
            place,
        }
    }

    pub fn solid(&self, s: &Scene, at: Cell3) -> bool {
        match self.craft {
            Some(id) => s
                .crafts
                .get(&id)
                .and_then(|c| c.grid.get(at))
                .is_some_and(|c| c.solid),
            None => s.ground.solid(at),
        }
    }
}

/// 计算沿接触法向需扣除的静止自重支撑冲量。
///
/// 按 `normal.y.abs()` 投影到竖直重力轴，确保重型载具平停或过微起伏时零自伤，
/// 同时避免重载车辆水平撞墙时误扣自重冲量。
pub(super) fn rest_impulse(mass: f32, gravity_mag: f32, dt: f32, normal: Vector) -> f32 {
    if !mass.is_finite() || !gravity_mag.is_finite() || !dt.is_finite() {
        return 0.0;
    }
    mass * gravity_mag.abs() * dt * REST_MARGIN * normal.y.abs()
}

/// 一方挨着的格子平均多耐撞；不允许碎就是无穷大。
pub(super) fn strength(s: &Scene, side: Option<CraftId>, cells: &[Cell3]) -> f32 {
    if cells.is_empty() {
        return f32::INFINITY;
    }
    let sum: f32 = cells
        .iter()
        .map(|&c| toughness(s, side, c).unwrap_or(f32::INFINITY))
        .sum();
    sum / cells.len() as f32
}

pub(super) fn cell_of(p: Vector) -> Cell3 {
    [p.x, p.y, p.z].map(|v| v.floor() as i32)
}

/// 压着的角上，两边各是哪一格。只搭着一条窄边时，按格心找会漏掉。
pub(super) fn meeting(
    s: &Scene,
    sides: &[Side; 2],
    p: Vector,
    (n, gap): (Vector, f32),
    out: &mut [Vec<Cell3>; 2],
) {
    let (a, b) = n.any_orthonormal_pair();
    for (u, v) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let q = p + (a * (u + v * 0.5) + b * (v - u * 0.5)) * 0.03;
        let at = [q - n * 0.3, q + n * (0.3 + gap)];
        // 搭着的边可能比这里的偏移还窄，所以两边各自找，不要求对上。
        for i in 0..2 {
            let c = cell_of(sides[i].place.inverse_transform_point(at[i]));
            if sides[i].solid(s, c) && !out[i].contains(&c) {
                out[i].push(c);
            }
        }
    }
}

/// `me` 这边贴着 `other` 的格子。`n` 朝外，从 `me` 指向 `other`。
pub(super) fn touching(
    s: &Scene,
    [me, other]: [&Side; 2],
    corners: &[Vector],
    n: Vector,
    gap: f32,
) -> Vec<Cell3> {
    let inner = me.place.rotation.inverse() * n;
    let (mut lo, mut hi) = (Vector::splat(f32::MAX), Vector::splat(f32::MIN));
    for &p in corners {
        let q = me.place.inverse_transform_point(p) - inner * 0.35;
        lo = lo.min(q);
        hi = hi.max(q);
    }
    let (lo, hi) = (
        cell_of(lo - Vector::splat(0.02)),
        cell_of(hi + Vector::splat(0.02)),
    );
    let mut out = Vec::new();
    for x in lo[0]..=hi[0].min(lo[0] + SPAN) {
        for y in lo[1]..=hi[1].min(lo[1] + SPAN) {
            for z in lo[2]..=hi[2].min(lo[2] + SPAN) {
                if !me.solid(s, [x, y, z]) {
                    continue;
                }
                let p = me.place * (point(mid([x, y, z])) + inner * (0.8 + gap));
                if other.solid(s, cell_of(other.place.inverse_transform_point(p))) {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// 这一格的材料多耐撞；不允许碎的返回 `None`。
pub(super) fn toughness(s: &Scene, side: Option<CraftId>, at: Cell3) -> Option<f32> {
    match side {
        Some(id) if s.tune.break_craft => Some(s.crafts.get(&id)?.grid.get(at)?.toughness),
        None if s.tune.break_ground => Some(s.ground.toughness(at)),
        _ => None,
    }
}

/// 要多大的冲量才碎：在 [`toughness`] 之上，撑着车轮的格子更结实。
pub(super) fn limit(s: &Scene, side: Option<CraftId>, at: Cell3) -> Option<f32> {
    let own = toughness(s, side, at)?;
    let grid = side.and_then(|id| s.crafts.get(&id)).map(|c| &c.grid);
    let axle = own >= FIRM && grid.is_some_and(|g| near_wheel(g, at));
    Some(if axle { own * AXLE } else { own })
}

/// 沿着相连的格子走两步以内有没有车轮。
fn near_wheel(grid: &Grid, at: Cell3) -> bool {
    let around = |c: Cell3| DIRS.map(|d| std::array::from_fn(|i| c[i] + d[i]));
    let wheel = |c: Cell3| grid.get(c).is_some_and(|c| c.part == Part::Wheel);
    around(at)
        .into_iter()
        .any(|next| wheel(next) || grid.get(next).is_some() && around(next).into_iter().any(wheel))
}
