//! 控制器、口位弱句柄与能量口节点补接，以及按伸缩能力更新工位、并批、提速与暂停状态。

use super::{ProcessSite, SharedState, PORT_ITEM_CAP, SUPPLY_BUF_CAP};
use mw_machine::Factory;
use mw_structure::PortKind;
use mw_world::{BlockAccess, BlockPos, ChunkPos, CHUNK_SIZE};
use std::sync::Weak;

impl ProcessSite {
    pub(super) fn scan_chunk(
        &self,
        factory: &Factory,
        world: &dyn BlockAccess,
        chunk: ChunkPos,
        state: &mut SharedState,
        touched: &mut bool,
    ) {
        if !mw_world::chunk_may_have(world, chunk, |b| self.is_controller(factory.base_block(b))) {
            return;
        }
        let origin = chunk.origin();
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let pos = origin.offset([x, y, z]);
                    let Some(block) = world.block(pos).map(|b| factory.base_block(b)) else {
                        continue;
                    };
                    if let Some(&spec_idx) = self.by_block.get(&block) {
                        self.insert_unit(state, pos, spec_idx);
                        *touched = true;
                    }
                }
            }
        }
    }

    /// 补接控制器、各口位弱句柄与能量口节点，并按当前能力设置工位/并批/提速/暂停。
    pub fn relink(&mut self, factory: &mut Factory) {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let positions: Vec<BlockPos> = state.units.keys().copied().collect();
        for pos in positions {
            let unit = state.units.get_mut(&pos).expect("just collected");
            unit.ctrl_id = factory.machines.machine_at(pos);
            if let Some(id) = unit.ctrl_id {
                if unit
                    .ctrl_machine
                    .as_ref()
                    .is_none_or(|w| w.strong_count() == 0)
                {
                    unit.ctrl_machine = factory.plant.machine_handle(id);
                }
            }
            unit.energy_node = unit
                .energy_port
                .and_then(|p| factory.extra_terminal_node(p));
            if let (Some(id), Some(node)) = (unit.ctrl_id, unit.energy_node) {
                if unit.formed {
                    factory.plant.set_machine_node(id, node);
                }
            }
            if let Some(ctrl_arc) = unit.ctrl_machine.as_ref().and_then(Weak::upgrade) {
                let mut ctrl = ctrl_arc.write().unwrap_or_else(|e| e.into_inner());
                ctrl.set_slots(unit.cap.slots);
                ctrl.set_bulk(unit.cap.bulk);
                ctrl.set_haste(unit.cap.haste_pct);
                if let Some(tier) = unit.cap.tier {
                    ctrl.set_tier(tier);
                }
            }
            for port in &mut unit.ports {
                if !matches!(
                    port.kind,
                    PortKind::ItemIn
                        | PortKind::ItemOut
                        | PortKind::FluidIn
                        | PortKind::FluidOut
                        | PortKind::Supply
                        | PortKind::Exhaust
                ) {
                    continue;
                }
                let alive = port.machine.as_ref().is_some_and(|w| w.strong_count() > 0);
                if !alive {
                    port.machine = factory
                        .machines
                        .machine_at(port.pos)
                        .and_then(|id| factory.plant.machine_handle(id));
                    if let Some(m) = port.machine.as_ref().and_then(Weak::upgrade) {
                        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
                        if port.kind == PortKind::ItemIn {
                            if let Some(assembly) = &unit.assembly {
                                assembly.set_input_capacity(port.index, &mut m);
                            } else {
                                for &item in &unit.accepted_inputs {
                                    m.input.set_capacity(item, PORT_ITEM_CAP);
                                }
                            }
                        } else if port.kind == PortKind::Supply {
                            if let Some(forming) = &unit.forming {
                                for item in forming.items() {
                                    m.input.set_capacity(item, 1);
                                }
                            }
                            if let Some(item) = unit.supply_item {
                                m.input.set_capacity(item, SUPPLY_BUF_CAP);
                            }
                        }
                    }
                }
            }
            unit.settle_supply();
            unit.sync_stall();
            unit.sync_budget();
            unit.sync_forming(factory.plant.now_ms());
            let hold = unit.assembly.is_some() || unit.should_hold();
            if let Some(ctrl_arc) = unit.ctrl_machine.as_ref().and_then(Weak::upgrade) {
                ctrl_arc
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .set_held(hold);
            }
        }
    }
}
