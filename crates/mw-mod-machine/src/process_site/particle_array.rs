//! 微粒收集阵列的工位能力。每个收集单元独立开批，由工场扣冷却液并预留出料。

use super::{ProcessCap, ProcessKind, ProcessSite, ProcessSpec};
use mw_machine::Plant;
use mw_structure::particle_array_blueprint::{
    MAX_PARTICLE_ARRAY_CELLS, PARTICLE_ARRAY_CTRL, PARTICLE_ARRAY_ID,
};
use mw_world::BlockPos;

fn capacity(segments: u32) -> ProcessCap {
    ProcessCap {
        slots: segments as usize,
        bulk: 1,
        haste_pct: 0,
        tier: None,
    }
}

/// 阵列专属配方由同名内容主题装入控制器工位。
pub(super) const PARTICLE_ARRAY_SPEC: ProcessSpec = ProcessSpec {
    blueprint_id: PARTICLE_ARRAY_ID,
    controller_block: PARTICLE_ARRAY_CTRL,
    station_block: PARTICLE_ARRAY_CTRL,
    default_kind: ProcessKind {
        tier: 6,
        input_cap: 0,
        output_cap: 64,
        tanks_in: &[4000],
        tanks_out: &[4000],
    },
    supply_item: None,
    supply_per_batch: 0,
    cap: capacity,
};

impl ProcessSite {
    /// 微粒阵列正在运行的单元数；其他结构或缺少当前读数时返回 `None`。
    pub fn particle_array_running_cells(&self, pos: BlockPos, plant: &Plant) -> Option<u8> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let unit = state.units.get(&pos)?;
        if self.specs[unit.spec_idx].blueprint_id != PARTICLE_ARRAY_ID {
            return None;
        }
        if unit.should_hold() {
            return Some(0);
        }
        let running = plant.scheduled_running_batches(unit.ctrl_id?)?;
        // 缩短后可能还留有旧批次。若运行数超过当前阵列容量，省略读数。
        let capacity = unit.cap.slots.min(usize::from(MAX_PARTICLE_ARRAY_CELLS));
        (running <= capacity).then_some(running as u8)
    }
}
