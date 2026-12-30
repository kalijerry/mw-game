//! 载具的增、删、改和摆放。外面来的数都在这里检查，不合格的不进求解器。
use crate::cell::{Cell, Cell3};
use crate::craft::{Craft, CraftId};
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::terrain::Parts;
use crate::world::{vector, Event, World};
use mw_motion::Pose;
use rapier3d::prelude::{RigidBodyBuilder, Rotation, Vector};
use std::collections::BTreeSet;
mod attach;
mod joined;
mod settle;

/// 一条边最长多少格。
pub const LONGEST: i32 = 192;
/// 包围盒最大体积，格。舱室搜索按它分配内存。
pub const ROOMIEST: i64 = 1 << 21;
/// 离原点多远以内算得准，格。更远时由宿主把原点挪过来。
pub const FARTHEST: f64 = 262_144.0;
/// 无核心下落体停稳后的休眠等待时长（秒），加速回收刚体配额。
const LOOSE_SLEEP_SECS: f32 = 0.15;

/// 为什么没有照办。这时什么都没变。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refuse {
    /// 没有这辆载具。
    Missing,
    /// 一格实心方块也没有，或总质量是零。
    Empty,
    /// 有的格子质量或耐撞不是正常的数。
    BadCell,
    /// 比 [`LONGEST`] 长，或包围盒超过 [`ROOMIEST`]。
    TooBig,
    /// 格子没有连成一整块。
    Apart,
    /// 姿态里有不正常的数，或离原点超过 [`FARTHEST`]。
    BadPose,
}

fn check_size(grid: &Grid) -> Result<(Cell3, Cell3), Refuse> {
    let (lo, hi) = grid.bounds().ok_or(Refuse::Empty)?;
    let size: [i64; 3] = std::array::from_fn(|i| i64::from(hi[i]) - i64::from(lo[i]) + 1);
    let too_big = lo.iter().chain(&hi).any(|v| v.abs() > 4 * LONGEST)
        || size.iter().any(|&s| s > i64::from(LONGEST))
        || size.iter().product::<i64>() > ROOMIEST;
    (!too_big).then_some((lo, hi)).ok_or(Refuse::TooBig)
}

fn check_cell(c: &Cell) -> Result<(), Refuse> {
    c.is_valid().then_some(()).ok_or(Refuse::BadCell)
}

fn check_grid(grid: &Grid) -> Result<(), Refuse> {
    check_size(grid)?;
    grid.iter().try_for_each(|(_, c)| check_cell(c))?;
    grid.is_body().then_some(()).ok_or(Refuse::Empty)
}

fn check_pose(p: &Pose) -> Result<(), Refuse> {
    let q = p.turn.0;
    let size: f64 = q.iter().map(|v| v * v).sum();
    let fine = p.at.iter().all(|v| v.abs() < FARTHEST)
        && p.velocity.iter().chain(&p.spin).all(|v| v.is_finite())
        && size.is_finite()
        && size > 1e-6;
    fine.then_some(()).ok_or(Refuse::BadPose)
}

impl World {
    /// 放一辆载具。
    ///
    /// # Errors
    ///
    /// 格子或姿态不合格时返回原因，见 [`Refuse`]。
    pub fn add(&mut self, grid: Grid, pose: &Pose) -> Result<CraftId, Refuse> {
        self.add_with(grid, pose, false)
    }

    /// 放一个无核心下落体：锁住转动、不自碎、不撞碎地形。
    ///
    /// # Errors
    ///
    /// 格子或姿态不合格时返回原因，见 [`Refuse`]。
    pub fn add_loose(&mut self, grid: Grid, pose: &Pose) -> Result<CraftId, Refuse> {
        self.add_with(grid, pose, true)
    }

    fn add_with(&mut self, grid: Grid, pose: &Pose, loose: bool) -> Result<CraftId, Refuse> {
        check_grid(&grid)?;
        check_pose(pose)?;
        grid.is_whole().then_some(()).ok_or(Refuse::Apart)?;
        Ok(self.insert(grid, pose, loose))
    }

    pub(crate) fn insert(&mut self, grid: Grid, pose: &Pose, loose: bool) -> CraftId {
        let mut builder = RigidBodyBuilder::dynamic()
            .ccd_enabled(true)
            // 连续碰撞对大块的方块外形不够可靠，再加上提前量，见测试 `fast_body_stops_at_wall`。
            .soft_ccd_prediction(8.0);
        if loose {
            builder = builder.lock_rotations();
        }
        let mut body = builder.build();
        if loose {
            body.activation_mut().time_until_sleep = LOOSE_SLEEP_SECS;
        }
        let handle = self.bodies.insert(body);
        let id = CraftId(self.next);
        self.next += 1;
        self.crafts
            .insert(id, Craft::new(grid, handle, &self.tune, loose));
        self.attach(id);
        self.place(id, pose);
        id
    }

    /// 移除一辆，返回它的格子。
    pub fn remove(&mut self, id: CraftId) -> Option<Grid> {
        self.motion.remove(&id);
        let mut craft = self.crafts.remove(&id)?;
        self.terrain
            .hold(&mut craft.chunks, BTreeSet::new(), self.now);
        self.owners.retain(|_, v| *v != id);
        self.bodies.remove(
            craft.body,
            &mut self.islands,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            &mut self.soft,
            true,
        );
        Some(craft.grid)
    }

    /// 改载具的一格：`None` 是拿走。断开的部分会成为新载具。返回发生的事。
    ///
    /// # Errors
    ///
    /// 见 [`World::edit_many`]。
    pub fn edit(
        &mut self,
        id: CraftId,
        at: Cell3,
        cell: Option<Cell>,
    ) -> Result<Vec<Event>, Refuse> {
        self.edit_many(id, &[(at, cell)])
    }

    /// 一次改很多格，只重算一遍，比逐格改快得多。
    ///
    /// # Errors
    ///
    /// 载具不存在、方块的数不正常或改完太大时返回原因，这时一格也没改。
    pub fn edit_many(
        &mut self,
        id: CraftId,
        changes: &[(Cell3, Option<Cell>)],
    ) -> Result<Vec<Event>, Refuse> {
        let craft = self.crafts.get_mut(&id).ok_or(Refuse::Missing)?;
        changes
            .iter()
            .filter_map(|(_, c)| c.as_ref())
            .try_for_each(check_cell)?;
        let single = match changes {
            [(at, cell)] => Some((*at, cell.is_some())),
            _ => None,
        };
        let old_bounds = craft.bounds;
        // 盒内放格或拆严格内侧的格，不会改变任何一个极值。
        let stays_in_bounds = single
            .zip(old_bounds)
            .is_some_and(|((at, occupied), (lo, hi))| {
                (0..3).all(|i| {
                    if occupied {
                        lo[i] <= at[i] && at[i] <= hi[i]
                    } else {
                        lo[i] < at[i] && at[i] < hi[i]
                    }
                })
            });
        let undo = craft.grid.edit_many(changes);
        let bounds = if stays_in_bounds {
            old_bounds
        } else if craft.grid.is_empty() {
            None
        } else {
            match check_size(&craft.grid) {
                Ok(bounds) => Some(bounds),
                Err(e) => {
                    let back: Vec<_> = undo.into_iter().rev().collect();
                    craft.grid.edit_many(&back);
                    return Err(e);
                }
            }
        };
        let joined = joined::still_whole(&craft.grid, &undo);
        let local = single
            .filter(|_| bounds.is_some() && bounds == old_bounds)
            .map(|(at, _)| at);
        let mut events = Vec::new();
        self.settle_edit(id, joined, local, &mut events);
        Ok(events)
    }
}
