//! 按蓝图元数据为新控制器建立单元初始状态。

use super::*;

impl ProcessSite {
    pub(super) fn insert_unit(&self, state: &mut SharedState, pos: BlockPos, spec_idx: usize) {
        let spec = &self.specs[spec_idx];
        let meta = &self.meta[spec_idx];
        state.units.entry(pos).or_insert_with(|| Unit {
            assembly: meta.assembly.clone().map(segmented_assembly::Assembly::new),
            tower_outlets: meta.tower_outlets.clone(),
            spec_idx,
            compartments: compartment_tank::new(spec),
            ctrl_id: None,
            ctrl_machine: None,
            formed: false,
            ever_formed: false,
            facing: Facing::North,
            segments: 0,
            cap: (spec.cap)(0),
            ports: Vec::new(),
            energy_port: None,
            energy_node: None,
            supply_item: meta.supply_item,
            supply_per_batch: spec.supply_per_batch,
            supply_buf: 0,
            supply_owed: 0,
            last_seq: 0,
            reactor: reactor::Reactor::for_blueprint(spec.blueprint_id),
            accepted_inputs: meta.accepted_inputs.clone(),
            forming: meta.forming.clone().map(forming::Forming::new),
            stall: ProcessStall::Unformed,
            issues: Vec::new(),
            extractor: (spec.blueprint_id == deposit_extractor::SPEC.blueprint_id)
                .then(deposit_extractor::Tower::default),
        });
    }
}
