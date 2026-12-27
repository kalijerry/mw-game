//! 工程陶瓷车间：粉体合成 → 球磨造粒 → 成形 → 排胶 → 烧结 → 金刚石磨削。
//!
//! 排胶炉和烧结炉要排在一条直线上；球磨和破碎出粉，要离炉子和磨床远一些。
//! 快速排胶省时间，每批少两个球；热压一炉只出两个，但不出废件。

use super::{Module, Plant, Step, Zone};

const CLEAN: u8 = 70;
const WIRED: &[Module] = &[Module::Control, Module::Power];
const FIRED: &[Module] = &[Module::Control, Module::Power, Module::Furnace];
const HOODED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Stage("cer_dust_hood"),
];
const PUMPED: &[Module] = &[Module::Control, Module::Power, Module::Pump];

const STEP: Step = Step {
    tier: 4,
    modules: WIRED,
    ..Step::EMPTY
};
const KILN: Step = Step {
    modules: FIRED,
    zone: Zone::Heat,
    ..STEP
};
/// 球磨、造粒和破碎：出粉的工位。
const POWDER: Step = Step {
    ms: 8_000,
    power: 80,
    modules: HOODED,
    zone: Zone::Dust,
    ..STEP
};
const PRESS: Step = Step {
    modules: PUMPED,
    ..STEP
};
const DEBIND: Step = Step {
    ms: 32_000,
    power: 100,
    modules: FIRED,
    long: true,
    zone: Zone::Heat,
    ..STEP
};
const SINTER: Step = Step { long: true, ..KILN };
/// 磨削按洁净度判件，超差的进废件。
const GRIND: Step = Step {
    power: 90,
    graded: true,
    scrap: "cer_scrap",
    zone: Zone::Finish,
    ..STEP
};

pub(super) const PLANT: Plant = Plant {
    name: "ceramic",
    terminal: "plant_terminal_ceramic",
    clean: CLEAN,
    needs: &[],
    steps: &[
        // 生坯废料回磨：烧之前的料磨回去还能用。
        Step {
            block: "cer_remill_sic",
            inputs: &[("cer_ring_chip", 8), ("resin", 1)],
            outputs: &[("cer_sic_granule", 8)],
            ..POWDER
        },
        Step {
            block: "cer_remill_zr",
            inputs: &[("cer_sheet_offcut", 8)],
            fluids_in: &[("water", 500)],
            outputs: &[("cer_zr_slurry", 2)],
            ..POWDER
        },
        // 排胶废气当燃料，用电降到三分之一；用不完的照旧送火炬。
        Step {
            block: "cer_sinter_ring_gas",
            inputs: &[("cer_ring_brown", 8)],
            fluids_in: &[("debind_gas", 400)],
            outputs: &[("cer_ring_blank", 8)],
            ms: 64_000,
            power: 100,
            ..SINTER
        },
        Step {
            block: "cer_nitrider",
            inputs: &[("powder_silicon", 8)],
            fluids_in: &[("nitrogen", 2000)],
            outputs: &[("cer_sin_powder", 8)],
            ms: 32_000,
            ..KILN
        },
        Step {
            block: "cer_carbide_furnace",
            inputs: &[("powder_quartz", 8), ("coke", 8)],
            outputs: &[("cer_sic_powder", 8)],
            ms: 32_000,
            power: 400,
            ..KILN
        },
        Step {
            block: "cer_zirconia_reactor",
            inputs: &[("zircon_sand", 4), ("magnesium", 1), ("lye", 1)],
            fluids_in: &[("water", 500)],
            outputs: &[("cer_zr_powder", 4)],
            ms: 16_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "cer_mill_sin",
            inputs: &[("cer_sin_powder", 8), ("resin", 1)],
            outputs: &[("cer_sin_granule", 8)],
            ..POWDER
        },
        Step {
            block: "cer_mill_sic",
            inputs: &[("cer_sic_powder", 8), ("resin", 1)],
            outputs: &[("cer_sic_granule", 8)],
            ..POWDER
        },
        Step {
            block: "cer_mill_zr",
            inputs: &[("cer_zr_powder", 4), ("resin", 1)],
            fluids_in: &[("water", 500)],
            outputs: &[("cer_zr_slurry", 4)],
            ..POWDER
        },
        Step {
            block: "cer_press_iso",
            inputs: &[("cer_sin_granule", 8)],
            outputs: &[("cer_ball_green", 8)],
            ms: 24_000,
            power: 300,
            ..PRESS
        },
        Step {
            block: "cer_press_dry",
            inputs: &[("cer_sic_granule", 8)],
            outputs: &[("cer_ring_green", 7), ("cer_ring_chip", 1)],
            ms: 4_000,
            power: 120,
            ..PRESS
        },
        Step {
            block: "cer_caster",
            inputs: &[("cer_zr_slurry", 4)],
            outputs: &[("cer_sheet_green", 8), ("cer_sheet_offcut", 2)],
            ms: 8_000,
            power: 60,
            ..PRESS
        },
        Step {
            block: "cer_debind_ball",
            inputs: &[("cer_ball_green", 8)],
            outputs: &[("cer_ball_brown", 8)],
            fluids_out: &[("debind_gas", 200)],
            ms: 64_000,
            ..DEBIND
        },
        Step {
            block: "cer_debind_ball_fast",
            inputs: &[("cer_ball_green", 8)],
            outputs: &[("cer_ball_brown", 6), ("cer_scrap", 2)],
            fluids_out: &[("debind_gas", 200)],
            ms: 24_000,
            power: 200,
            ..DEBIND
        },
        Step {
            block: "cer_debind_ring",
            inputs: &[("cer_ring_green", 8)],
            outputs: &[("cer_ring_brown", 8)],
            fluids_out: &[("debind_gas", 200)],
            ..DEBIND
        },
        Step {
            block: "cer_debind_sheet",
            inputs: &[("cer_sheet_green", 8)],
            outputs: &[("cer_sheet_brown", 8)],
            fluids_out: &[("debind_gas", 200)],
            ..DEBIND
        },
        Step {
            block: "cer_sinter_gas",
            inputs: &[("cer_ball_brown", 8)],
            fluids_in: &[("nitrogen", 1000)],
            outputs: &[("cer_ball_blank", 7), ("cer_scrap", 1)],
            ms: 64_000,
            ..SINTER
        },
        Step {
            block: "cer_sinter_hot",
            inputs: &[("cer_ball_brown", 2)],
            outputs: &[("cer_ball_blank", 2)],
            ms: 12_000,
            power: 600,
            ..SINTER
        },
        Step {
            block: "cer_sinter_ring",
            inputs: &[("cer_ring_brown", 8)],
            outputs: &[("cer_ring_blank", 8)],
            ms: 64_000,
            power: 300,
            ..SINTER
        },
        Step {
            block: "cer_sinter_sheet",
            inputs: &[("cer_sheet_brown", 8)],
            outputs: &[("cer_sheet_blank", 8)],
            ms: 48_000,
            power: 300,
            ..SINTER
        },
        Step {
            block: "cer_diamond_press",
            inputs: &[("graphite_powder", 8), ("iron_ingot", 1)],
            outputs: &[("diamond_grit", 4)],
            ms: 32_000,
            power: 600,
            ..STEP
        },
        Step {
            block: "cer_grind_ball",
            inputs: &[("cer_ball_blank", 8), ("diamond_grit", 2)],
            outputs: &[("cer_bearing", 4)],
            ms: 16_000,
            ..GRIND
        },
        Step {
            block: "cer_grind_ball_lean",
            inputs: &[("cer_ball_blank", 8), ("diamond_grit", 1)],
            outputs: &[("cer_bearing", 3)],
            ms: 10_000,
            ..GRIND
        },
        Step {
            block: "cer_grind_ring",
            inputs: &[("cer_ring_blank", 8), ("diamond_grit", 1)],
            outputs: &[("cer_seal_ring", 8)],
            ms: 16_000,
            ..GRIND
        },
        Step {
            block: "cer_grind_insert",
            inputs: &[("cer_sheet_blank", 8), ("diamond_grit", 1)],
            outputs: &[("cer_insert", 8)],
            ms: 16_000,
            ..GRIND
        },
        Step {
            block: "cer_crusher",
            inputs: &[("cer_scrap", 8)],
            outputs: &[("cer_sic_powder", 2)],
            ..POWDER
        },
    ],
};
