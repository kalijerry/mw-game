//! 成型车间的模具规格、换模状态和订单换模预览。

use super::{ProcessCap, ProcessKind, ProcessSite, ProcessSpec, Unit};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::{Machine, MachineView};
use mw_runtime::{Reader, Writer};
use mw_structure::{
    forming_blueprint::{FORMING_TIERS, MAX_SEGMENTS, MIN_SEGMENTS},
    PortKind,
};
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

const CHANGE_MS: u64 = 5_000;
const MODES: [(&str, &str); 4] = [
    ("press", "forming_mold_press"),
    ("lathe_t1", "forming_mold_turn"),
    ("wire_drawer_t1", "forming_mold_draw"),
    ("former_t1", "forming_mold_shape"),
];

pub(super) const fn spec(index: usize) -> ProcessSpec {
    let (blueprint_id, controller_block, _, _) = FORMING_TIERS[index];
    ProcessSpec {
        blueprint_id,
        controller_block,
        station_block: controller_block,
        default_kind: ProcessKind {
            tier: (index + 2) as u8,
            input_cap: 64,
            output_cap: 64,
            tanks_in: &[],
            tanks_out: &[],
        },
        supply_item: None,
        supply_per_batch: 0,
        cap: capacity,
    }
}

fn capacity(segments: u32) -> ProcessCap {
    let segments = segments.clamp(MIN_SEGMENTS, MAX_SEGMENTS);
    ProcessCap {
        slots: ((segments - 1) / 2) as usize,
        bulk: 1,
        haste_pct: 0,
        tier: None,
    }
}

pub(crate) use mw_structure::forming_blueprint::is_forming_controller as controller;

fn needs_change(active: Option<u8>, target: u8) -> bool {
    active.is_some_and(|mode| mode != target)
}

pub(crate) struct Catalog {
    recipes: BTreeMap<u32, u8>,
    items: [Option<u32>; MODES.len()],
}

impl Catalog {
    pub(crate) fn new(items: &ItemRegistry, recipes: &RecipeRegistry) -> Self {
        let mut modes = BTreeMap::new();
        for (id, recipe) in recipes.all().iter().enumerate() {
            let mode = MODES
                .iter()
                .position(|&(station, _)| recipe.station == station);
            // 车间专用的装配坯精锻配方也使用成型模。
            let mode = mode.or_else(|| (recipe.station == "forming_controller_t2").then_some(3));
            if let Some(mode) = mode {
                modes.insert(id as u32, mode as u8);
            }
        }
        Self {
            recipes: modes,
            items: MODES.map(|(_, key)| items.id(key).map(|id| id.0)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Change {
    target: u8,
    ready_at: u64,
}

pub(crate) struct Forming {
    pub(super) catalog: Arc<Catalog>,
    active: Option<u8>,
    change: Option<Change>,
}

/// 成型车间当前阻止新批次开工的换模条件。
#[derive(Clone, Copy)]
pub enum FormingWait {
    /// 缺少选中配方所需的模具。
    MissingMold(&'static str),
    /// 等全部在制工位结束，之后才能换模。
    Busy {
        /// 全部工位空闲后还要经过的换模时间（毫秒）。
        wait_ms: u64,
    },
    /// 正在换模，包含剩余游戏毫秒。
    Changing(u64),
}

impl Forming {
    pub(super) fn new(catalog: Arc<Catalog>) -> Self {
        Self {
            catalog,
            active: None,
            change: None,
        }
    }

    fn requested(&self, machine: &Machine) -> Option<u8> {
        let recipe_id = if machine.remaining_batches() > 0 {
            machine.ordered().map(|r| r.id)
        } else {
            machine.recipe_choice()
        };
        self.catalog.recipes.get(&recipe_id?).copied()
    }

    pub(super) fn items(&self) -> impl Iterator<Item = u32> + '_ {
        self.catalog.items.iter().copied().flatten()
    }

    pub(super) fn next_event(&self) -> Option<u64> {
        self.change.map(|change| change.ready_at)
    }

    pub(super) fn interrupted(&mut self) {
        self.change = None;
    }

    fn prepare(&mut self, requested: Option<u8>, installed: bool, busy: bool, now: u64) -> bool {
        let Some(target) = requested.filter(|_| installed) else {
            self.change = None;
            return false;
        };
        if self.active == Some(target) || (!busy && !needs_change(self.active, target)) {
            self.active = Some(target);
            self.change = None;
            return true;
        }
        if busy {
            self.change = None;
            return false;
        }
        match self.change {
            Some(change) if change.target == target => {
                if now >= change.ready_at {
                    self.active = Some(target);
                    self.change = None;
                    return true;
                }
            }
            _ => {
                self.change = Some(Change {
                    target,
                    ready_at: now.saturating_add(CHANGE_MS),
                });
            }
        }
        false
    }

    pub(super) fn save(&self, out: &mut Writer) {
        out.u8(self.active.unwrap_or(u8::MAX));
        out.u8(self.change.map_or(u8::MAX, |c| c.target));
        out.u64(self.change.map_or(0, |c| c.ready_at));
    }

    pub(super) fn load(&mut self, src: &mut Reader<'_>) -> Result<(), String> {
        fn mode(raw: u8) -> Result<Option<u8>, String> {
            match raw {
                0..=3 => Ok(Some(raw)),
                u8::MAX => Ok(None),
                _ => Err("成型车间存档模具无效".into()),
            }
        }
        self.active = mode(src.u8()?)?;
        let target = mode(src.u8()?)?;
        let ready_at = src.u64()?;
        self.change = target.map(|target| Change { target, ready_at });
        Ok(())
    }
}

impl Unit {
    fn mold_installed(&self, forming: &Forming, mode: u8) -> bool {
        let Some(item) = forming.catalog.items[usize::from(mode)] else {
            return false;
        };
        self.ports
            .iter()
            .filter(|p| p.kind == PortKind::Supply)
            .filter_map(|p| p.machine.as_ref().and_then(Weak::upgrade))
            .any(|rack| {
                rack.read()
                    .unwrap_or_else(|e| e.into_inner())
                    .input
                    .count(item)
                    > 0
            })
    }

    pub(super) fn sync_forming(&mut self, now: u64) {
        let Some(mut forming) = self.forming.take() else {
            return;
        };
        if let Some(ctrl) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) {
            let mut machine = ctrl.write().unwrap_or_else(|e| e.into_inner());
            let mode = forming.requested(&machine);
            let installed = mode.is_some_and(|mode| self.mold_installed(&forming, mode));
            let ready =
                self.formed && forming.prepare(mode, installed, !machine.batches().is_empty(), now);
            machine.set_start_budget(if ready { None } else { Some(0) });
        }
        if !self.formed {
            forming.interrupted();
        }
        self.forming = Some(forming);
    }
}

impl ProcessSite {
    pub(super) fn replaces_forming(&self, old: BlockId, new: BlockId) -> bool {
        [old, new].into_iter().any(|block| {
            self.by_block
                .get(&block)
                .is_some_and(|&idx| self.meta[idx].forming.is_some())
        })
    }

    /// 预览同一车间顺序加工这些配方的换模次数和合计游戏毫秒。
    /// 首次装模不计等待，正在换到首道配方的模具时只计余量。
    /// 未知配方或未成形的成型车间返回空。
    pub fn forming_preview(&self, pos: BlockPos, recipes: &[u32], now: u64) -> Option<(u64, u64)> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let unit = state.units.get(&pos).filter(|unit| unit.formed)?;
        let forming = unit.forming.as_ref()?;
        let mut current = forming.active;
        let mut changes = 0_u64;
        let mut wait_ms = 0_u64;
        for (index, recipe) in recipes.iter().enumerate() {
            let next = *forming.catalog.recipes.get(recipe)?;
            if needs_change(current, next) {
                changes += 1;
                let wait = forming
                    .change
                    .filter(|change| index == 0 && change.target == next)
                    .map_or(CHANGE_MS, |change| change.ready_at.saturating_sub(now));
                wait_ms = wait_ms.saturating_add(wait);
            }
            current = Some(next);
        }
        Some((changes, wait_ms))
    }

    /// 当前选中的作业是否需要模具、等待清空工位或等待换模完成。
    pub fn forming_wait(&self, pos: BlockPos, now: u64) -> Option<FormingWait> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let unit = state.units.get(&pos).filter(|u| u.formed)?;
        let forming = unit.forming.as_ref()?;
        let ctrl = unit.ctrl_machine.as_ref().and_then(Weak::upgrade)?;
        let machine = ctrl.read().unwrap_or_else(|e| e.into_inner());
        let mode = forming.requested(&machine)?;
        if !unit.mold_installed(forming, mode) {
            return Some(FormingWait::MissingMold(MODES[usize::from(mode)].1));
        }
        if !needs_change(forming.active, mode) {
            return None;
        }
        if !machine.batches().is_empty() {
            return Some(FormingWait::Busy { wait_ms: CHANGE_MS });
        }
        let remaining = forming
            .change
            .filter(|change| change.target == mode)
            .map_or(CHANGE_MS, |change| change.ready_at.saturating_sub(now));
        Some(FormingWait::Changing(remaining))
    }
}
#[cfg(test)]
mod tests;
