//! 重力方块与需支撑方块的待查队列，规则移植自 `mw_world::gravity` 与 `mw_world::support`。
//!
//! 重力队列按当前环境重力主导方向自下而上处理：在 [`FallMode::Grid`] 下把本步产生的
//! 待查格延后到步末并回，每个重力方块每步最多落一格，整根沙柱每步一起下移一格；
//! 在 [`FallMode::Bodies`] 下按列级悬空判定并仅在悬空格间做有界 6 邻接子簇切分，
//! 输出到 [`FallOut::loose`] 移交给宿主，不直接修改格子；支撑队列自下而上依次掉落。

use crate::cells::{arr, Cells, Pos};
use crate::fall_cluster::{collect_floating_cluster, downstream_order, up_face, GravityVec};
use crate::waiting::Waiting;
use mw_world::support::{holds, supports};
use mw_world::{coord, support_face, BlockId, BlockPos, Coord, Face, AIR, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 队列键：`(y, x, z)`。
pub(crate) type Key = (Coord, Coord, Coord);

/// 重力方块下落模式。不写入存档，由宿主每次启动时设置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FallMode {
    /// 逐格下落（默认，也是宿主刚体交接失败时的兜底规则）。
    #[default]
    Grid,
    /// 将悬空重力方块按有界连通子簇输出到 [`crate::Proposed::loose`]，由宿主交给刚体物理处理。
    Bodies,
}

pub(crate) fn key(p: BlockPos) -> Key {
    (p.y, p.x, p.z)
}

pub(crate) fn key_of(p: Pos) -> Key {
    (p[1], p[0], p[2])
}

pub(crate) fn pos_of(k: Key) -> Pos {
    [k.1, k.0, k.2]
}

fn at(k: Key) -> BlockPos {
    BlockPos::new(k.1, k.0, k.2)
}

fn is_active(k: Key, active: Option<&BTreeSet<Pos>>) -> bool {
    active.is_none_or(|set| set.contains(&pos_of(k).map(|c| c.div_euclid(coord(CHUNK_SIZE)))))
}

/// 一个下落步的结果。
#[derive(Default)]
pub(crate) struct FallOut {
    /// 本步改变的格子。
    pub(crate) changed: Vec<BlockPos>,
    /// 碎掉或掉落的方块，原位置已写成空气，由宿主换成物品。
    pub(crate) broke: Vec<(Pos, BlockId)>,
    /// `Bodies` 模式下本步移交给宿主的悬空重力方块有界连通子簇。
    pub(crate) loose: Vec<Vec<(Pos, BlockId)>>,
}

/// 待查格。`mode`、`gravity_vec`、`handed`、`grid_only`、`defer_counts` 不写入存档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FallQueue {
    pub(crate) mode: FallMode,
    pub(crate) gravity_vec: GravityVec,
    pub(crate) gravity: Waiting,
    pub(crate) support: Waiting,
    pub(crate) handed: BTreeSet<Key>,
    pub(crate) grid_only: BTreeSet<Key>,
    pub(crate) defer_counts: BTreeMap<Key, u8>,
}

impl FallQueue {
    pub(crate) fn fall_dir(&self) -> Option<[i32; 3]> {
        self.gravity_vec.fall_dir()
    }

    pub(crate) fn is_gravity_active(&self) -> bool {
        self.fall_dir().is_some()
    }

    pub(crate) fn up_face(&self) -> Option<Face> {
        self.fall_dir().map(up_face)
    }

    fn notice_support(&mut self, pos: BlockPos) {
        self.support.insert(key(pos));
        for f in Face::ALL {
            self.support.insert(key(pos.neighbor(f)));
        }
    }

    /// 一个下落步：仅处理 `active` 内的重力格与支撑格，范围外的留着不动。
    pub(crate) fn step_in(
        &mut self,
        cells: &mut Cells,
        gravity: usize,
        support: usize,
        active: Option<&BTreeSet<Pos>>,
    ) -> FallOut {
        self.gravity.wake(active);
        self.support.wake(active);
        let mut out = FallOut::default();
        self.step_gravity(cells, gravity, active, &mut out);
        self.step_support(cells, support, active, &mut out);
        out
    }

    fn step_gravity(
        &mut self,
        cells: &mut Cells,
        budget: usize,
        active: Option<&BTreeSet<Pos>>,
        out: &mut FallOut,
    ) {
        let Some(down) = self.fall_dir() else {
            return;
        };
        let up = down.map(|c| -c);
        let reg = cells.reg();
        let mut next = BTreeSet::new();
        let mut lateral = (down[1] == 0).then(|| {
            let mut items = Vec::new();
            while let Some(k) = self.gravity.pop(active, false) {
                items.push(k);
            }
            items.sort_unstable_by_key(|&k| downstream_order(k, down));
            VecDeque::from(items)
        });

        for _ in 0..budget {
            let popped = if let Some(q) = lateral.as_mut() {
                q.pop_front()
            } else {
                self.gravity.pop(active, down == [0, 1, 0])
            };
            let Some(k) = popped else {
                break;
            };
            let pos = at(k);
            let Some(block) = cells
                .block(pos)
                .filter(|&b| reg.def(b).is_some_and(|d| d.falling))
            else {
                self.handed.remove(&k);
                self.grid_only.remove(&k);
                self.defer_counts.remove(&k);
                continue;
            };
            let product = cells.water_contact_product(block);
            if let Some(hardened) = crate::water_contact::product(cells, pos, product) {
                cells.set(pos, hardened);
                out.changed.push(pos);
                continue;
            }
            let below = pos.offset(down);
            let Some(under) = cells.block(below) else {
                continue;
            };
            let use_grid =
                self.mode == FallMode::Grid || product.is_some() || self.grid_only.contains(&k);
            if !use_grid && self.handed.contains(&k) {
                continue;
            }
            if use_grid {
                if under == AIR || reg.is_liquid(under) {
                    let moved =
                        crate::water_contact::product(cells, below, product).unwrap_or(block);
                    cells.set(below, moved);
                    cells.set(pos, AIR);
                    out.changed.extend([pos, below]);
                    if self.grid_only.remove(&k) {
                        self.grid_only.insert(key(below));
                    }
                    next.insert(key(below));
                    next.insert(key(pos.offset(up)));
                } else if !supports(reg, under) {
                    cells.set(pos, AIR);
                    out.changed.push(pos);
                    out.broke.push((arr(pos), block));
                    self.handed.remove(&k);
                    self.grid_only.remove(&k);
                    self.defer_counts.remove(&k);
                    next.insert(key(pos.offset(up)));
                } else {
                    self.grid_only.remove(&k);
                    self.defer_counts.remove(&k);
                }
                continue;
            }
            let under_falling = reg.def(under).is_some_and(|d| d.falling);
            if under != AIR && !reg.is_liquid(under) && !under_falling && !supports(reg, under) {
                cells.set(pos, AIR);
                out.changed.push(pos);
                out.broke.push((arr(pos), block));
                self.handed.remove(&k);
                self.grid_only.remove(&k);
                self.defer_counts.remove(&k);
                next.insert(key(pos.offset(up)));
                continue;
            }
            let may_float = under == AIR
                || reg.is_liquid(under)
                || under_falling
                || self.handed.contains(&key(below));
            if !may_float {
                self.defer_counts.remove(&k);
                continue;
            }
            if let Some(collected) =
                collect_floating_cluster(cells, pos, down, &self.handed, &self.grid_only)
            {
                for &(p, _) in &collected.cells {
                    self.handed.insert(key_of(p));
                }
                out.loose.push(collected.cells);
                for ok in collected.overflow {
                    if self.handed.contains(&ok) {
                        continue;
                    }
                    if let Some(q) = lateral.as_mut() {
                        if is_active(ok, active) {
                            q.push_back(ok);
                        } else {
                            self.gravity.insert(ok);
                        }
                    } else {
                        self.gravity.insert(ok);
                    }
                }
            }
        }
        if let Some(q) = lateral {
            self.gravity.extend(q);
        }
        // 本步产生的待查格在循环结束后才并回，确保每个重力方块每个下落步最多落一格；
        // 只保留当前仍是重力方块的格子，避免空气格占用后续步的预算。
        for k in next {
            if cells
                .block(at(k))
                .is_some_and(|b| reg.def(b).is_some_and(|d| d.falling))
            {
                self.gravity.insert(k);
            }
        }
    }

    fn step_support(
        &mut self,
        cells: &mut Cells,
        budget: usize,
        active: Option<&BTreeSet<Pos>>,
        out: &mut FallOut,
    ) {
        let reg = cells.reg();
        for _ in 0..budget {
            let Some(k) = self.support.pop(active, false) else {
                break;
            };
            let pos = at(k);
            let Some(block) = cells.block(pos) else {
                continue;
            };
            let product = cells.water_contact_product(block);
            if let Some(hardened) = crate::water_contact::product(cells, pos, product) {
                cells.set(pos, hardened);
                out.changed.push(pos);
                continue;
            }
            if !reg.def(block).is_some_and(|d| d.needs_support) {
                continue;
            }
            let Some(under) = cells.block(pos.neighbor(support_face(reg, block))) else {
                continue;
            };
            if !holds(reg, block, under) {
                let back = cells
                    .waterlog(pos)
                    .and_then(|f| reg.fluid_block(f.kind, f.level))
                    .or_else(|| reg.submerged_in(block))
                    .unwrap_or(AIR);
                cells.set(pos, back);
                out.changed.push(pos);
                out.broke.push((arr(pos), block));
                self.notice_support(pos);
            }
        }
    }
}
