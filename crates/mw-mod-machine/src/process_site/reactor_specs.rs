//! 化工反应炉各档工位、液槽和催化床接入通用工艺宿主。

use super::{ProcessCap, ProcessKind, ProcessSpec};
use mw_structure::chem_reactor_blueprint::{BLUEPRINTS, CONTROLLERS};
use mw_structure::industry_structures_1::chamber_stations;

fn reactor_cap(segments: u32) -> ProcessCap {
    ProcessCap {
        slots: chamber_stations(segments).unwrap_or(1) as usize,
        bulk: 1,
        haste_pct: 0,
        tier: None,
    }
}

pub(super) const fn spec(index: usize) -> ProcessSpec {
    ProcessSpec {
        blueprint_id: BLUEPRINTS[index],
        controller_block: CONTROLLERS[index],
        station_block: CONTROLLERS[index],
        default_kind: ProcessKind {
            tier: index as u8 + 2,
            input_cap: 64,
            output_cap: 64,
            tanks_in: &[4000, 2000],
            tanks_out: &[4000, 4000],
        },
        supply_item: Some("catalyst"),
        supply_per_batch: 1,
        cap: reactor_cap,
    }
}
