//! 纳米碳厂：催化剂上气相沉积出石墨烯和纳米管，酸洗回收金属，再分散或纺丝。数值都是暂定。
//!
//! 智能时代的厂（六档）。产物由炉型和催化剂决定：短管快、量大，长管慢、能纺丝。
//! 尾气里的氢要接走或送火炬，没处去整座炉子停；废酸接出去再生，接不走同样停。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 2000;

/// 沉积炉要加热炉段。
const HOT: &[Module] = &[Module::Control, Module::Power, Module::Furnace];
/// 酸槽要泵组。
const WET: &[Module] = &[Module::Control, Module::Power, Module::Pump];
/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];

const STEP: Step = Step {
    tier: 6,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "nano",
    terminal: "plant_terminal_nano",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "nano_cvd_short_t6",
            inputs: &[("nano_catalyst_ni", 1)],
            fluids_in: &[("light_gas", 1_000)],
            outputs: &[("cnt_short_soot", 8)],
            fluids_out: &[("hydrogen", 1_000)],
            ms: 8_000,
            power: 300,
            modules: HOT,
            ..STEP
        },
        Step {
            block: "nano_cvd_long_t6",
            inputs: &[("nano_catalyst_fe", 1)],
            fluids_in: &[("ethylene", 1_000)],
            outputs: &[("cnt_forest", 4)],
            fluids_out: &[("hydrogen", 1_000)],
            ms: 24_000,
            power: 300,
            modules: HOT,
            ..STEP
        },
        Step {
            block: "nano_cvd_graphene_t6",
            inputs: &[("copper_foil", 4)],
            fluids_in: &[("light_gas", 500)],
            outputs: &[("graphene_foil", 4)],
            fluids_out: &[("hydrogen", 500)],
            ms: 12_000,
            power: 300,
            modules: HOT,
            ..STEP
        },
        Step {
            block: "nano_wash_short_t6",
            inputs: &[("cnt_short_soot", 32)],
            fluids_in: &[("hydrochloric_acid", 800)],
            outputs: &[("nanotube_short", 32), ("powder_nickel", 1)],
            fluids_out: &[("spent_acid", 800)],
            ms: 16_000,
            power: 80,
            modules: WET,
            ..STEP
        },
        Step {
            block: "nano_wash_long_t6",
            inputs: &[("cnt_forest", 16)],
            fluids_in: &[("hydrochloric_acid", 800)],
            outputs: &[("nanotube_long", 16), ("powder_iron", 1)],
            fluids_out: &[("spent_acid", 800)],
            ms: 16_000,
            power: 80,
            modules: WET,
            ..STEP
        },
        Step {
            block: "nano_etch_t6",
            inputs: &[("graphene_foil", 8)],
            fluids_in: &[("hydrochloric_acid", 400)],
            outputs: &[("graphene_sheet", 8), ("powder_copper", 4)],
            fluids_out: &[("spent_acid", 400)],
            ms: 16_000,
            power: 80,
            modules: WET,
            ..STEP
        },
        Step {
            block: "nano_disperser_t6",
            inputs: &[("nanotube_short", 8), ("plate_plastic", 1)],
            outputs: &[("conductive_filler", 8)],
            ms: 8_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "nano_spinner_t6",
            inputs: &[("nanotube_long", 8)],
            outputs: &[("nanotube_filament", 1)],
            ms: 16_000,
            power: 150,
            ..STEP
        },
    ],
};
