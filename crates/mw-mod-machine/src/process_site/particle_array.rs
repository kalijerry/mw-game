//! 微粒收集阵列的工位能力。每个收集单元独立开批，由工场扣冷却液并预留出料。

use super::{ProcessCap, ProcessKind, ProcessSpec};
use mw_structure::particle_array_blueprint::{PARTICLE_ARRAY_CTRL, PARTICLE_ARRAY_ID};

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
