//! 地壳萃取塔只使用宿主交来的完整勘测类型，在工艺结构的公共口位间生产。

mod save;
mod view;
pub use view::DepositExtractionProgress;

use super::{ProcessCap, ProcessKind, ProcessSite, ProcessSpec, Unit};
use mw_machine::{ItemId, Machine};
use mw_oredist::extractor::{round, DepKind};
use mw_oredist::extractor_cycle::Cycle;
use mw_oredist::world_remote_extractor::MEDIUM_WEIGHT;
use mw_power::{LoadReq, Port, Power};
use mw_structure::deposit_extractor_blueprint::{CONTROLLER, ID};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::Weak;

const DEMAND: Power = 16_000;
const WORK_PER_BLOCK: u64 = 2_000;
const MEDIUM_PER_BLOCK_ML: u32 = 100;
pub(super) const MEDIUM: &str = "extractor_focus_medium";

pub(super) const SPEC: ProcessSpec = ProcessSpec {
    blueprint_id: ID,
    controller_block: CONTROLLER,
    station_block: CONTROLLER,
    default_kind: ProcessKind {
        tier: 6,
        input_cap: 0,
        output_cap: 64,
        tanks_in: &[4000],
        tanks_out: &[],
    },
    supply_item: None,
    supply_per_batch: 0,
    cap: |segments| ProcessCap {
        slots: 1,
        bulk: 1,
        haste_pct: 0,
        tier: Some(tier(segments)),
    },
};

fn tier(segments: u32) -> u8 {
    if segments == 7 {
        7
    } else {
        6
    }
}

fn rate(segments: u32) -> u64 {
    u64::from(tier(segments) - 5)
}

#[derive(Default)]
pub(crate) struct Tower {
    ordinary: Cycle,
    focused: Cycle,
    focus: Option<ItemId>,
    work: u64,
    grant: Option<Grant>,
}

#[derive(Clone, Copy)]
struct Grant {
    at_ms: u64,
    item: ItemId,
    boosted: bool,
    rate: u64,
}

impl Tower {
    pub(super) fn has_survey(&self) -> bool {
        self.ordinary.next_item().is_some()
    }
    fn install(&mut self, parts: Vec<(ItemId, u32)>) -> Result<(), &'static str> {
        if self.ordinary.components() == parts.as_slice() {
            return Ok(());
        }
        let ordinary = Cycle::new(parts).ok_or("矿床成分权重无效")?;
        let focus = self
            .focus
            .filter(|item| ordinary.components().iter().any(|&(id, _)| id == *item));
        let focused = boosted(&ordinary, focus)?;
        self.ordinary = ordinary;
        self.focused = focused;
        self.focus = focus;
        self.work = 0;
        self.grant = None;
        Ok(())
    }

    fn focus(&mut self, item: ItemId) -> Result<(), &'static str> {
        if !self.ordinary.components().iter().any(|&(id, _)| id == item) {
            return Err("该成分未完成勘测");
        }
        let focus = (self.focus != Some(item)).then_some(item);
        self.focused = boosted(&self.ordinary, focus)?;
        self.focus = focus;
        self.grant = None;
        Ok(())
    }

    fn next_item(&self, machine: &Machine, medium: Option<u32>) -> Option<(ItemId, bool)> {
        let focused = self
            .focused
            .next_item()
            .filter(|_| has_medium(machine, medium));
        let item = focused.or_else(|| self.ordinary.next_item())?;
        Some((item, focused.is_some()))
    }

    fn plan(&self, unit: &Unit, medium: Option<u32>) -> Option<(LoadReq, ItemId, bool)> {
        if !unit.formed {
            return None;
        }
        let tier = tier(unit.segments);
        let port = Port {
            node: unit.energy_node?,
            tier: 7,
            width: 3,
            seq: 0,
        };
        let machine = unit.ctrl_machine.as_ref()?.upgrade()?;
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        let (item, boosted) = self.next_item(&machine, medium)?;
        if machine.output.space(item) == 0 {
            return None;
        }
        Some((
            LoadReq {
                id: 0,
                port,
                min_tier: tier,
                demand: DEMAND,
            },
            item,
            boosted,
        ))
    }

    fn deliver(&mut self, machine: &mut Machine, medium: Option<u32>, now_ms: u64) {
        let Some(grant) = &mut self.grant else {
            return;
        };
        let elapsed = now_ms.saturating_sub(grant.at_ms);
        grant.at_ms = now_ms;
        self.work = (self.work + elapsed.saturating_mul(grant.rate).min(WORK_PER_BLOCK))
            .min(WORK_PER_BLOCK);
        if self.work < WORK_PER_BLOCK || machine.output.space(grant.item) == 0 {
            return;
        }
        if grant.boosted {
            let Some(tank) = machine.tanks_in.first() else {
                return;
            };
            let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
            if !matches!(tank.contents(), Some((id, ml)) if Some(id) == medium && ml >= MEDIUM_PER_BLOCK_ML)
            {
                return;
            }
            tank.drain(MEDIUM_PER_BLOCK_ML);
            self.focused.commit();
        } else {
            self.ordinary.commit();
        }
        machine.output.insert(grant.item, 1);
        self.work = 0;
        self.grant = None;
    }
}

fn boosted(cycle: &Cycle, focus: Option<ItemId>) -> Result<Cycle, &'static str> {
    let Some(focus) = focus else {
        return Ok(Cycle::default());
    };
    let mut weights = cycle.components().to_vec();
    if let Some((_, weight)) = weights.iter_mut().find(|(id, _)| *id == focus) {
        *weight = weight
            .checked_add(MEDIUM_WEIGHT)
            .ok_or("矿床成分权重无效")?;
    }
    Cycle::new(weights).ok_or("矿床成分权重无效")
}

fn has_medium(machine: &Machine, medium: Option<u32>) -> bool {
    machine.tanks_in.first().is_some_and(|tank| {
        matches!(
            tank.read().unwrap_or_else(|e| e.into_inner()).contents(),
            Some((id, ml)) if Some(id) == medium && ml >= MEDIUM_PER_BLOCK_ML
        )
    })
}

impl ProcessSite {
    /// 写入所在区域已完成成分勘测的类型。调用方负责从权威勘测读数筛选并按类型提供。
    pub fn survey_deposit_extractor(
        &self,
        pos: BlockPos,
        complete: Vec<(String, Vec<(String, u32)>)>,
        resolve: impl Fn(&str) -> Option<ItemId>,
    ) -> Result<(), &'static str> {
        let mut distinct = BTreeMap::new();
        for (name, comp) in complete {
            if let Some(prev) = distinct.insert(name, comp.clone()) {
                if prev != comp {
                    return Err("同一矿床类型的完整成分不一致");
                }
            }
        }
        let kinds: Vec<_> = distinct
            .into_iter()
            .map(|(name, comp)| DepKind { name, comp })
            .collect();
        let parts = round(&kinds, &vec![true; kinds.len()], None);
        let parts = parts
            .into_iter()
            .map(|(name, weight)| resolve(&name).map(|id| (id, weight)).ok_or("矿石未登记"))
            .collect::<Result<Vec<_>, _>>()?;
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let tower = state
            .units
            .get_mut(&pos)
            .and_then(|unit| unit.extractor.as_mut())
            .ok_or("此处没有地壳萃取塔")?;
        tower.install(parts)
    }

    /// 指向完整勘测的某个成分。再次选择同一成分关闭定向。
    pub fn focus_deposit_extractor(&self, pos: BlockPos, item: ItemId) -> Result<(), &'static str> {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let tower = state
            .units
            .get_mut(&pos)
            .and_then(|unit| unit.extractor.as_mut())
            .ok_or("此处没有地壳萃取塔")?;
        tower.focus(item)
    }
}

impl Unit {
    pub(super) fn extractor_request(&self, medium: Option<u32>) -> Option<LoadReq> {
        self.extractor.as_ref()?.plan(self, medium).map(|p| p.0)
    }

    pub(super) fn extractor_step(
        &mut self,
        now_ms: u64,
        medium: Option<u32>,
        grants: &mut impl Iterator<Item = Power>,
    ) {
        let plan = self
            .extractor
            .as_ref()
            .and_then(|tower| tower.plan(self, medium));
        let Some(tower) = &mut self.extractor else {
            return;
        };
        tower.grant = plan.and_then(|(_, item, boosted)| {
            (grants.next() == Some(DEMAND)).then_some(Grant {
                at_ms: now_ms,
                item,
                boosted,
                rate: rate(self.segments),
            })
        });
    }

    pub(super) fn extractor_event(&self, now_ms: u64) -> Option<u64> {
        let tower = self.extractor.as_ref()?;
        let grant = tower.grant.as_ref()?;
        Some(now_ms.saturating_add((WORK_PER_BLOCK - tower.work).div_ceil(grant.rate).max(1)))
    }

    pub(super) fn deliver_extractor(&mut self, now_ms: u64, medium: Option<u32>) {
        let Some(tower) = &mut self.extractor else {
            return;
        };
        let Some(ctrl) = self.ctrl_machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        if self.formed && self.energy_node.is_some() {
            let mut ctrl = ctrl.write().unwrap_or_else(|e| e.into_inner());
            tower.deliver(&mut ctrl, medium, now_ms);
        } else {
            tower.grant = None;
        }
    }
}
