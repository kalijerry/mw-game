//! 无核心下落体：把失去支撑或越出附着空间的方块簇搬进独立空间，交给物理刚体按惯性与重力运动。
mod collapse;
pub use collapse::{CollapseBody, CollapseImpact};

use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, State};
use crate::gather::Stop;
use crate::heading::{rest, Heading};
use crate::launch::bounds;
use mw_motion::{Pose, Quat};
use mw_space_store::{CarryError, SpaceKey, Spaces, LIMIT};
use mw_vehicle::{Grid, Refuse, FARTHEST};
use mw_world::{coord, delta3, BlockAccess, BlockId, BlockPos, Coord, World, AIR};
use std::collections::BTreeMap;

/// 同时存在的无核心下落体上限（不计普通载具残骸），超过时返回 [`Stop::Busy`] 由宿主延后重试。
pub const LOOSE_MOST: usize = 128;

/// 无核心下落体的单团格数预算，独立于载具归集上限。
pub const LOOSE_CELLS: usize = 4096;

/// `Pose::turn` 四元数长度平方的最小合法值，与 `mw-vehicle` 一致。
const MIN_QUAT_NORM_SQ: f64 = 1e-6;

/// `Region::around` 水平原点按 1024 格对齐；预留余量避免转换 `Coord` 时饱和。
const REGION_MARGIN: f64 = 2048.0;

impl Fleet {
    /// 把给定的方块簇搬进新的附着空间，生成无核心、初速度为零的刚体并归入 [`Self::wrecks`]。
    ///
    /// 跳过核心检查和 `gather` 的天然方块地面判定，供重力方块等真实下落使用。
    /// 刚体锁住转动、不自碎也不撞碎地形；停稳后由 [`Self::clear_wrecks`] 对齐放回世界，
    /// 放不下时拆成掉落物。
    ///
    /// # Errors
    ///
    /// 不能搬运的原因见 [`Stop`]，此时世界和空间没有改动。
    pub fn loose(
        &mut self,
        world: &mut World,
        spaces: &mut Spaces,
        catalog: &Catalog,
        cells: &[(BlockPos, BlockId)],
    ) -> Result<SpaceKey, Stop> {
        if cells.is_empty() {
            return Err(Stop::Empty);
        }
        self.check_active_loose()?;
        // 先去重并校验数量上限，避免超大输入触发无效的世界查询。
        let unique = collect_unique(cells)?;
        for (&p, &block) in &unique {
            let actual = world.block(p).ok_or(Stop::Unloaded(p))?;
            if actual == AIR || actual != block {
                return Err(Stop::OutOfRange);
            }
            if !world.may_edit(p) {
                return Err(Stop::Locked(p));
            }
            if catalog.cell(block).is_none() {
                return Err(Stop::OutOfRange);
            }
        }
        let Some((&anchor, _)) = unique.first_key_value() else {
            return Err(Stop::Empty);
        };
        let mut entries = Vec::with_capacity(unique.len());
        for (&p, &block) in &unique {
            let Some(c) = catalog.cell(block) else {
                return Err(Stop::OutOfRange);
            };
            let at = [
                p.x.checked_sub(anchor.x).ok_or(Stop::OutOfRange)?,
                p.y.checked_sub(anchor.y).ok_or(Stop::OutOfRange)?,
                p.z.checked_sub(anchor.z).ok_or(Stop::OutOfRange)?,
            ];
            entries.push((delta3(at, [0; 3]), c));
        }
        let grid = Grid::from_cells(entries);
        let pose = Pose {
            at: [anchor.x as f64, anchor.y as f64, anchor.z as f64],
            ..rest(Quat::IDENTITY)
        };
        // 先让物理点头，再动世界。
        let id = self
            .physics
            .add(grid, &pose, true)
            .map_err(refuse_to_stop)?;
        let positions: Vec<BlockPos> = unique.keys().copied().collect();
        let (key, _) = match spaces.lift(world, &positions, anchor) {
            Ok(lifted) => lifted,
            Err(e) => {
                self.physics.remove(id);
                return Err(match e {
                    CarryError::Unloaded(p) => Stop::Unloaded(p),
                    CarryError::Refused(p) => Stop::Locked(p),
                    CarryError::Nothing => Stop::Empty,
                    _ => Stop::OutOfRange,
                });
            }
        };
        for p in &positions {
            self.physics.ground_changed(*p);
        }
        self.berths.insert(
            key,
            Berth {
                state: State::Live(id),
                heading: Heading::North,
                core: None,
                loose: true,
                bounds: spaces.get(key).map_or(([0; 3], [0; 3]), bounds),
                before: pose,
            },
        );
        Ok(key)
    }

    /// 直接以给定局部方块簇与外层姿态创建无核心下落体，保留位置、朝向、初线速度与角速度。
    ///
    /// 供太空站、旋转大环或移动载具越界交接使用：方块已从原附着空间移出，无需查询或改动主世界。
    /// `cells` 使用相对 `pose` 的局部格子坐标；刚体归入 [`Self::wrecks`]，复用 [`LOOSE_MOST`]、
    /// [`LOOSE_CELLS`] 上限及完整合法性校验。
    ///
    /// # Errors
    ///
    /// 输入为空、超量、重复坐标冲突、含空气或目录未知方块、空间坐标越界、姿态非法或
    /// 无核心下落体已达 [`LOOSE_MOST`] 时返回 [`Stop`]，此时 `spaces` 与车队均没有改动。
    pub fn spawn_loose(
        &mut self,
        spaces: &mut Spaces,
        catalog: &Catalog,
        cells: &[(BlockPos, BlockId)],
        pose: &Pose,
    ) -> Result<SpaceKey, Stop> {
        if cells.is_empty() {
            return Err(Stop::Empty);
        }
        self.check_active_loose()?;
        let pose = normalize_pose(pose).ok_or(Stop::OutOfRange)?;
        let unique = collect_unique(cells)?;
        let mut entries = Vec::with_capacity(unique.len());
        for (&p, &block) in &unique {
            if ![p.x, p.y, p.z]
                .iter()
                .all(|v| (coord(-LIMIT)..coord(LIMIT)).contains(v))
            {
                return Err(Stop::OutOfRange);
            }
            if block == AIR {
                return Err(Stop::OutOfRange);
            }
            let Some(c) = catalog.cell(block) else {
                return Err(Stop::OutOfRange);
            };
            entries.push((delta3([p.x, p.y, p.z], [0; 3]), c));
        }
        let grid = Grid::from_cells(entries);
        // 先让物理点头，再创建空间，确保任何失败都不污染 Spaces 或 berths。
        let id = self
            .physics
            .add(grid, &pose, true)
            .map_err(refuse_to_stop)?;
        let key = spaces.create(None);
        let whole = spaces
            .get_mut(key)
            .is_some_and(|s| unique.iter().all(|(&p, &block)| s.set(p, block).is_some()));
        if !whole {
            spaces.remove(key);
            self.physics.remove(id);
            return Err(Stop::OutOfRange);
        }
        self.berths.insert(
            key,
            Berth {
                state: State::Live(id),
                heading: Heading::North,
                core: None,
                loose: true,
                bounds: spaces.get(key).map_or(([0; 3], [0; 3]), bounds),
                before: pose,
            },
        );
        Ok(key)
    }

    fn check_active_loose(&self) -> Result<(), Stop> {
        let active = self.berths.values().filter(|b| b.loose).count();
        if active >= LOOSE_MOST {
            return Err(Stop::Busy);
        }
        Ok(())
    }
}

/// 校验并去重输入方块簇：同坐标异块返回 [`Stop::OutOfRange`]，超过 [`LOOSE_CELLS`] 返回 [`Stop::TooMany`]。
fn collect_unique(cells: &[(BlockPos, BlockId)]) -> Result<BTreeMap<BlockPos, BlockId>, Stop> {
    let mut unique: BTreeMap<BlockPos, BlockId> = BTreeMap::new();
    for &(p, block) in cells {
        if let Some(&prev) = unique.get(&p) {
            if prev != block {
                return Err(Stop::OutOfRange);
            }
            continue;
        }
        if unique.len() >= LOOSE_CELLS {
            return Err(Stop::TooMany);
        }
        unique.insert(p, block);
    }
    Ok(unique)
}

/// 校验外层姿态有限性及坐标范围，并将合法非单位四元数归一化。
fn normalize_pose(pose: &Pose) -> Option<Pose> {
    let max_horiz = Coord::MAX as f64 - REGION_MARGIN;
    let at_ok = pose.at.iter().all(|v| v.is_finite())
        && pose.at[0].abs() < max_horiz
        && pose.at[1].abs() < FARTHEST
        && pose.at[2].abs() < max_horiz;
    let vel_ok = pose
        .velocity
        .iter()
        .chain(&pose.spin)
        .all(|v| v.is_finite());
    let q = pose.turn.0;
    let norm_sq: f64 = q.iter().map(|v| v * v).sum();
    if !at_ok || !vel_ok || !norm_sq.is_finite() || norm_sq <= MIN_QUAT_NORM_SQ {
        return None;
    }
    let norm = norm_sq.sqrt();
    Some(Pose {
        at: pose.at,
        turn: Quat(q.map(|v| v / norm)),
        velocity: pose.velocity,
        spin: pose.spin,
    })
}

fn refuse_to_stop(e: Refuse) -> Stop {
    match e {
        Refuse::Empty => Stop::Empty,
        _ => Stop::OutOfRange,
    }
}
