//! 结构支撑只检查已提交的拆改。宿主在每个 120 Hz 物理步开始时调用一次
//! [PhysicsState::step_structural]，按返回的原格与编号核对并原子移交刚体。
//! 成功后照常通知格子变化；未提交时用 [PhysicsState::retry_detachment] 放回队列。
//! 静态支撑图用整数承载余量，方块与动态刚体始终由宿主交接，本模块不修改地形。
mod codec;
mod graph;
pub(crate) use codec::TAG;

use crate::cells::{arr, bp};
use crate::{PhysicsRead, PhysicsState, Pos};
use graph::Scan;
use mw_world::{BlockId, BlockPos, Face, AIR};
use std::collections::{BTreeMap, BTreeSet};

/// 单步至多检查这些种子或展开这些结构格，每个展开至多读六个邻格。
pub const CHECKS_PER_STEP: usize = 256;
/// 每个维度的活动结构刚体上限。已移交且尚未落定的也要计入。
pub const ACTIVE_LIMIT: usize = 8;
/// 支撑最多传播的格数。半径 14 的六邻接球只有 4089 格，超大图的截面
/// 即使全部按最强支撑保守估计，也不会影响从中心起算的判定。
pub const MAX_STRENGTH: u8 = 13;

/// 由宿主按本世界方块编号登记的材质。单位为可传递的格数，每过一格衰减一。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strength {
    /// 由正下方托住时的最大余量，上限 [MAX_STRENGTH]。
    pub bearing: u8,
    /// 水平悬挑与悬挂的最大余量，零表示不能承受剪力。
    pub shear: u8,
}

/// 规则由宿主显式启用。只有登记的普通实心格参与剥离，其余实心地面只作支撑。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StructuralRules {
    /// 允许悬空簇整体下落。
    pub structural_collapse: bool,
    /// 允许失去底座的竖向连通柱绕底边倾倒，可独立启用。
    pub rigid_toppling: bool,
    /// 本世界允许移交的无状态建材。
    pub materials: BTreeMap<BlockId, Strength>,
}

/// 待核对的脱离事件。格子仍归地形所有，核对并提交后才交给刚体。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detachment {
    /// 原世界格子和方块编号，六面连通。
    pub cells: Vec<(BlockPos, BlockId)>,
    /// 倾倒柱底下的支点格。无支点则整体自由下落。
    pub pivot: Option<BlockPos>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Structural {
    rules: StructuralRules,
    pending: BTreeSet<BlockPos>,
    waiting: BTreeMap<Pos, BTreeSet<BlockPos>>,
    scan: Option<Scan>,
}

impl Structural {
    fn invalidate(&mut self, p: BlockPos) {
        if self.scan.as_ref().is_some_and(|s| s.touches(p)) {
            // 扫描完成前种子仍在 pending，换过支撑后从头复核。
            self.scan = None;
        }
    }

    pub(crate) fn changed(&mut self, p: BlockPos, removed: bool) {
        if !safe(p) {
            return;
        }
        self.invalidate(p);
        if removed {
            for face in Face::ALL {
                let q = p.neighbor(face);
                if safe(q) {
                    self.pending.insert(q);
                }
            }
        }
    }

    pub(crate) fn loaded(&mut self, chunk: Pos) {
        if let Some(mut seeds) = self.waiting.remove(&chunk) {
            self.pending.append(&mut seeds);
        }
    }

    pub(crate) fn unloaded(&mut self, chunks: &[Pos]) {
        if self
            .scan
            .as_ref()
            .is_some_and(|s| chunks.iter().any(|&chunk| s.bounds.touches_chunk(chunk)))
        {
            self.scan = None;
        }
    }

    fn defer(&mut self, seed: BlockPos, missing: BlockPos) {
        self.pending.remove(&seed);
        let chunk = missing.chunk();
        let key = [chunk.x, chunk.y, chunk.z];
        self.waiting.entry(key).or_default().insert(seed);
        self.scan = None;
    }

    fn step(&mut self, view: &dyn PhysicsRead, slots: usize) -> Vec<Detachment> {
        let mut out = Vec::new();
        let mut budget = CHECKS_PER_STEP;
        while budget > 0 && out.len() < slots {
            if self.scan.is_none() {
                let Some(&seed) = self.pending.first() else {
                    break;
                };
                budget -= 1;
                let Some(id) = view.block(arr(seed)) else {
                    self.defer(seed, seed);
                    continue;
                };
                if !self.rules.member(view, id) {
                    self.pending.remove(&seed);
                    continue;
                }
                self.scan = Some(Scan::start(seed, id));
            }
            let scan = self.scan.as_mut().unwrap();
            if let Err(missing) = scan.expand(view, &self.rules, &mut budget) {
                let seed = scan.seed();
                self.defer(seed, missing);
                continue;
            }
            if !scan.complete() {
                break;
            }
            let done = self.scan.take().unwrap();
            done.extract(&self.rules, &mut self.pending, &mut out, slots);
            // 等宿主核对并提交，不能在同一份旧视图上再次处理被截断的邻簇。
            if !out.is_empty() {
                break;
            }
        }
        out
    }
}

impl PhysicsState {
    /// 设置结构求解规则。关闭两个开关时不保留队列，也不增加存档字节。
    pub fn set_structural_rules(&mut self, rules: StructuralRules) {
        if !rules.structural_collapse && !rules.rigid_toppling {
            self.structural = None;
        } else {
            let s = self.structural.get_or_insert_with(Default::default);
            if s.rules != rules {
                s.rules = rules;
                s.scan = None;
            }
        }
    }

    /// 尚未完成复核的种子，包括等待区块加载的种子。
    pub fn pending_structural(&self) -> usize {
        self.structural.as_ref().map_or(0, |s| {
            s.pending.len() + s.waiting.values().map(BTreeSet::len).sum::<usize>()
        })
    }

    /// 在一个固定物理步内复核支撑。传入同维度已占用的活动刚体数，配额满时原样顺延。
    /// 竖直柱与支撑规则适用于向下的重力场，失重或非竖直场暂停复核。
    pub fn step_structural(&mut self, view: &dyn PhysicsRead, active: usize) -> Vec<Detachment> {
        let [x, y, z] = self.gravity();
        if x != 0.0 || z != 0.0 || y > -crate::MIN_GRAVITY || active >= ACTIVE_LIMIT {
            return Vec::new();
        }
        self.structural
            .as_mut()
            .map_or_else(Vec::new, |s| s.step(view, ACTIVE_LIMIT - active))
    }

    /// 宿主移交失败，原位置仍属地形，下次重新核对全部受影响的格子。
    pub fn retry_detachment(&mut self, event: &Detachment) {
        if let Some(s) = &mut self.structural {
            for &(p, _) in &event.cells {
                if safe(p) {
                    s.invalidate(p);
                    s.pending.insert(p);
                }
            }
        }
    }

    /// 按地形实际提交的缺口排队。爆破与普通拆除入口也会代为通知。
    pub fn structural_removed(&mut self, removed: impl IntoIterator<Item = Pos>) {
        if let Some(s) = &mut self.structural {
            let mut removed = removed.into_iter().map(bp).filter(|&p| safe(p));
            let Some(first) = removed.next() else {
                return;
            };
            let Some(second) = removed.next() else {
                s.pending.remove(&first);
                s.changed(first, true);
                return;
            };
            // 只排缺口的外邻格。爆破体积内部即使有数千格也不耗后续步的搜索配额。
            let holes: std::collections::HashSet<_> =
                [first, second].into_iter().chain(removed).collect();
            for &p in &holes {
                s.invalidate(p);
                s.pending.remove(&p);
                for face in Face::ALL {
                    let q = p.neighbor(face);
                    if safe(q) && !holes.contains(&q) {
                        s.pending.insert(q);
                    }
                }
            }
        }
    }
}

fn safe(p: BlockPos) -> bool {
    mw_world::in_horizontal_bounds(p.x, p.z)
        && p.y != mw_world::Coord::MIN
        && p.y != mw_world::Coord::MAX
}

impl StructuralRules {
    fn member(&self, view: &dyn PhysicsRead, id: BlockId) -> bool {
        id != AIR
            && self.materials.contains_key(&id)
            && view.registry().def(id).is_some_and(|d| {
                d.solid
                    && !d.usable
                    && !d.falling
                    && !d.needs_support
                    && d.body.is_none()
                    && d.break_ms != mw_world::UNBREAKABLE
            })
    }
}
