//! 齿轮传动网络耦合、转动格汇总与对外只读查询接口。

use super::{side_of_face, to_cell, to_pos, DrivenTrain, GearSolve, BASE_CAPACITY};
use crate::cables::drive::{Drives, Part};
use crate::cables::CableMap;
use mw_geartrain::{Axis, Fault, Part as GearPart, Side, Train, Turning, RPM_EPS};
use mw_world::{BlockId, BlockPos, Face};
use std::collections::{BTreeMap, BTreeSet};

/// 登记在方块表里的无浮点齿轮零件类型（不含动力源与负载）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::cables) enum GearBlock {
    Shaft(Axis),
    Small(Axis),
    Large(Axis),
    Corner(Side, Side),
}

impl GearBlock {
    pub(super) fn from_part(part: GearPart) -> Option<Self> {
        match part {
            GearPart::Shaft(axis) => Some(Self::Shaft(axis)),
            GearPart::Small(axis) => Some(Self::Small(axis)),
            GearPart::Large(axis) => Some(Self::Large(axis)),
            GearPart::Corner(a, b) => Some(Self::Corner(a, b)),
            GearPart::Source { .. } | GearPart::Load { .. } => None,
        }
    }

    pub(super) fn into_part(self) -> GearPart {
        match self {
            Self::Shaft(axis) => GearPart::Shaft(axis),
            Self::Small(axis) => GearPart::Small(axis),
            Self::Large(axis) => GearPart::Large(axis),
            Self::Corner(a, b) => GearPart::Corner(a, b),
        }
    }
}

impl Drives {
    /// 记录最新一次齿轮解算结果，并清掉依赖传动状态的 `turned` 缓存。
    pub(in crate::cables) fn store_gears(&self, next: Option<GearSolve>) {
        *self.gears.lock().unwrap_or_else(|e| e.into_inner()) = next;
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// 被任意齿轮传动串（无论是否停转）认领的动力源，旧直传逻辑不再接管。
    pub(in crate::cables) fn is_gear_claimed(&self, pos: BlockPos) -> bool {
        let guard = self.gears.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .is_some_and(|g| g.cell_to_train.contains_key(&pos))
    }

    pub(in crate::cables) fn couple_gears(
        &self,
        gear: &GearSolve,
        attach: &mut BTreeMap<BlockPos, usize>,
    ) -> (BTreeSet<BlockPos>, BTreeSet<BlockPos>, Vec<DrivenTrain>) {
        let mut claimed = BTreeSet::new();
        let mut driven = BTreeSet::new();
        let mut running = Vec::new();
        for &id in &gear.claimed_trains {
            let train = &gear.solved.trains[id];
            let sources: Vec<(BlockPos, f64)> = train
                .sources
                .iter()
                .map(|&cell| {
                    let pos = to_pos(cell);
                    let cap = self
                        .source_specs
                        .get(&pos)
                        .map_or(BASE_CAPACITY, |&(_, c)| c);
                    (pos, cap)
                })
                .collect();
            let loads: BTreeSet<BlockPos> = train
                .loads
                .iter()
                .map(|&c| {
                    gear.load_owner
                        .get(&c)
                        .copied()
                        .unwrap_or_else(|| to_pos(c))
                })
                .collect();
            claimed.extend(sources.iter().map(|&(p, _)| p));
            claimed.extend(loads.iter().copied());
            if gear.faults[id].is_some() || sources.is_empty() || loads.is_empty() {
                continue;
            }
            let Some(&node) = attach.get(&sources[0].0) else {
                continue;
            };
            for &(src, _) in &sources {
                attach.insert(src, node);
                driven.insert(src);
            }
            for &home in &loads {
                attach.insert(home, node);
            }
            running.push(DrivenTrain {
                node,
                sources,
                demand: train.demand,
                loads: loads.len(),
            });
        }
        (claimed, driven, running)
    }

    pub(in crate::cables) fn append_gear_turned(
        &self,
        on: &[BlockPos],
        out: &mut BTreeSet<BlockPos>,
    ) {
        let guard = self.gears.lock().unwrap_or_else(|e| e.into_inner());
        let Some(gear) = guard.as_ref() else {
            return;
        };
        let active_sources: BTreeSet<BlockPos> = on.iter().copied().collect();
        for &id in &gear.claimed_trains {
            if gear.faults[id].is_some() {
                continue;
            }
            let mut count = 0usize;
            let mut active_cap = 0.0;
            for &c in &gear.solved.trains[id].sources {
                let pos = to_pos(c);
                if active_sources.contains(&pos) {
                    count += 1;
                    active_cap += self
                        .source_specs
                        .get(&pos)
                        .map_or(BASE_CAPACITY, |&(_, cap)| cap);
                }
            }
            if count == 0 || active_cap + RPM_EPS < gear.solved.trains[id].demand {
                continue;
            }
            for &(pos, part) in &gear.train_cells[id] {
                if matches!(part, GearPart::Load { .. }) {
                    continue;
                }
                for face in Face::ALL {
                    if !part.has_port(side_of_face(face)) {
                        continue;
                    }
                    let n = pos.neighbor(face);
                    if !self.at.contains_key(&n) {
                        out.insert(n);
                    }
                }
            }
        }
    }
}

impl CableMap {
    /// 登记一个齿轮传动零件（轴、小齿轮、大齿轮或正交转角齿轮）。
    /// 传入动力源或负载会直接忽略。
    pub fn register_gear_part(&mut self, block: BlockId, part: GearPart) {
        if let Some(gb) = GearBlock::from_part(part) {
            self.layout = None;
            self.drives.kinds.insert(block, Part::Gear(gb));
        }
    }

    /// 查询 `pos` 所在齿轮传动串的停因；正常运转或不在齿轮传动串上返回 `None`。
    pub fn gear_fault(&self, pos: BlockPos) -> Option<Fault> {
        let guard = self.drives.gears.lock().unwrap_or_else(|e| e.into_inner());
        let gear = guard.as_ref()?;
        let &id = gear.cell_to_train.get(&pos)?;
        gear.faults[id]
    }

    /// 查询 `pos` 实际生效的带符号转速；停转时返回 `Some(0.0)`，未接入返回 `None`。
    pub fn gear_rpm(&self, pos: BlockPos) -> Option<f64> {
        let guard = self.drives.gears.lock().unwrap_or_else(|e| e.into_inner());
        let gear = guard.as_ref()?;
        let &id = gear.cell_to_train.get(&pos)?;
        if gear.faults[id].is_some() {
            return Some(0.0);
        }
        let cell = gear
            .home_cell
            .get(&pos)
            .copied()
            .unwrap_or_else(|| to_cell(pos));
        gear.solved.cells.get(&cell).map(|t| t.rpm)
    }

    /// 查询 `pos` 在解算结果中的原始转速与零时刻相位（供渲染与准星读取）。
    pub fn gear_turning(&self, pos: BlockPos) -> Option<Turning> {
        let guard = self.drives.gears.lock().unwrap_or_else(|e| e.into_inner());
        let gear = guard.as_ref()?;
        let cell = gear
            .home_cell
            .get(&pos)
            .copied()
            .unwrap_or_else(|| to_cell(pos));
        gear.solved.cells.get(&cell).copied()
    }

    /// 查询 `pos` 所属传动串的汇总数据与生效停因。
    pub fn gear_train_at(&self, pos: BlockPos) -> Option<(Train, Option<Fault>)> {
        let guard = self.drives.gears.lock().unwrap_or_else(|e| e.into_inner());
        let gear = guard.as_ref()?;
        let &id = gear.cell_to_train.get(&pos)?;
        Some((gear.solved.trains[id].clone(), gear.faults[id]))
    }

    /// Cells that rotation reaches from the sources `turning` accepts: the ones
    /// a gearbox or source touches, and the ones a shaft points at.
    pub fn turned_cells(&self, turning: impl Fn(BlockPos) -> bool) -> BTreeSet<BlockPos> {
        self.drives.turned(turning)
    }

    /// Whether a water wheel or wind hub touches `pos`.
    pub fn touches_source(&self, pos: BlockPos) -> bool {
        let part = |f: Face| self.drives.at.get(&pos.neighbor(f));
        Face::ALL
            .into_iter()
            .any(|f| part(f) == Some(&Part::Source))
    }

    /// Whether `block` turns, passes on or turns rotation.
    pub fn is_drive_part(&self, block: BlockId) -> bool {
        self.drives.kinds.contains_key(&block) || self.motors.is_part(block)
    }

    /// Register a source that drives one touching machine without a cable.
    pub fn register_direct_drive(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Source);
    }

    /// Register an engine that drives machines through shafts and feeds no cable.
    pub fn register_shaft_engine(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Engine);
    }

    /// Let `variant` (another look or facing of `base`) be the same drive part.
    pub(crate) fn alias_drive(&mut self, base: BlockId, variant: BlockId) {
        if let Some(&part) = self.drives.kinds.get(&base) {
            self.layout = None;
            self.drives.kinds.insert(variant, part);
        }
    }

    /// Register a drive shaft lying along `axis` (0 y, 1 x, 2 z).
    pub fn register_drive_shaft(&mut self, block: BlockId, axis: u8) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Shaft(axis));
    }

    /// Register a gearbox, which carries rotation any way.
    pub fn register_gearbox(&mut self, block: BlockId) {
        self.layout = None;
        self.drives.kinds.insert(block, Part::Gearbox);
    }
}
