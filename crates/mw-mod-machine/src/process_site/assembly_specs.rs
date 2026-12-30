//! 分段装配线复用既有控制器方块，生产由独立的分段规则推进。

use super::{ProcessCap, ProcessKind, ProcessSpec};
use mw_structure::segmented_assembly_blueprint::ASSEMBLY_TIERS;

fn capacity(segments: u32) -> ProcessCap {
    ProcessCap {
        slots: segments.clamp(3, 7) as usize,
        bulk: 1,
        haste_pct: 0,
        tier: None,
    }
}

pub(super) const fn spec(index: usize) -> ProcessSpec {
    let (blueprint_id, controller_block, tier) = ASSEMBLY_TIERS[index];
    ProcessSpec {
        blueprint_id,
        controller_block,
        station_block: controller_block,
        default_kind: ProcessKind {
            tier,
            input_cap: 0,
            output_cap: 64,
            tanks_in: &[],
            tanks_out: &[],
        },
        supply_item: None,
        supply_per_batch: 0,
        cap: capacity,
    }
}
