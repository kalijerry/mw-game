//! 通孔板与快洗刻蚀。各段均使用独立进料，保留单面板和常规刻蚀线。

use super::Step;
use mw_mod_plant::Module;

const STATION: Step = Step {
    tier: 5,
    power: 80,
    ms: 4_000,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const BATH: Step = Step {
    block: "via_bath",
    inputs: &[("pcb_drilled", 4), ("copper_foil", 1)],
    outputs: &[("via_seed", 4)],
    ..STATION
};

pub(super) const PLATE: Step = Step {
    block: "via_plater",
    inputs: &[("via_seed", 4), ("copper_plate", 1)],
    outputs: &[("via_copper", 4)],
    ms: 8_000,
    ..STATION
};

pub(super) const ETCH: Step = Step {
    block: "via_etch_t4",
    inputs: &[("via_copper", 4)],
    fluids_in: &[("sulfuric_acid", 100)],
    outputs: &[("pcb_etched", 4)],
    ..STATION
};

pub(super) const FEED: Step = Step {
    block: "smd_feeder",
    inputs: &[("pcb_masked", 4), ("smd_part", 4)],
    outputs: &[("smd_loaded", 4)],
    ..STATION
};

pub(super) const HEAT: Step = Step {
    block: "smd_preheat",
    inputs: &[("smd_loaded", 4)],
    outputs: &[("smd_warm", 4)],
    ..STATION
};

pub(super) const PEAK: Step = Step {
    block: "smd_peak",
    inputs: &[("smd_warm", 4)],
    fluids_in: &[("molten_tin", 40)],
    outputs: &[("smd_hot", 4)],
    ms: 6_000,
    ..STATION
};

pub(super) const COOL: Step = Step {
    block: "smd_cool",
    inputs: &[("smd_hot", 4)],
    outputs: &[("pcb_soldered", 4)],
    ..STATION
};

pub(super) const SOFT: Step = Step {
    block: "ion_softener",
    inputs: &[("filter_t1", 1)],
    fluids_in: &[("water", 2_000)],
    outputs: &[("water_soft", 16)],
    ..STATION
};

pub(super) const MEMBRANE: Step = Step {
    block: "ion_membrane",
    inputs: &[("water_soft", 16), ("filter_t2", 1)],
    outputs: &[("water_ro", 12)],
    fluids_out: &[("waste_water", 500)],
    ms: 8_000,
    ..STATION
};

pub(super) const EXCHANGE: Step = Step {
    block: "ion_exchange",
    inputs: &[("water_ro", 12), ("ion_beads", 1)],
    outputs: &[("water_di", 12), ("ion_spent", 1)],
    ..STATION
};

pub(super) const POLISH: Step = Step {
    block: "ion_polish",
    inputs: &[("water_di", 12), ("filter_t3", 1)],
    outputs: &[("water_up", 12)],
    ..STATION
};

// 一张曝光片仍用同样的氢。额外消耗一份清洗水，把单批时间从十二秒缩至六秒。
const RINSE: Step = Step {
    fluids_in: &[("hydrogen", 50)],
    outputs: &[("chip_g2", 8)],
    ms: 6_000,
    graded: true,
    scrap: "fines_silicon",
    ..STATION
};

pub(super) const SURFACE: Step = Step {
    block: "rinse_surface",
    inputs: &[("wafer_g2", 1), ("water_ro", 1)],
    ..RINSE
};

pub(super) const ION: Step = Step {
    block: "rinse_ion",
    inputs: &[("wafer_g2", 1), ("water_di", 1)],
    ..RINSE
};

pub(super) const PURE: Step = Step {
    block: "rinse_pure",
    inputs: &[("wafer_g2", 1), ("water_up", 1)],
    ..RINSE
};

/// 水质限制有效洁净度，实际合格数仍由共用良率表决定。
pub(super) fn water_limit(block: &str) -> Option<u8> {
    match block {
        "rinse_surface" => Some(90),
        "rinse_ion" => Some(95),
        "rinse_pure" => Some(100),
        _ => None,
    }
}
