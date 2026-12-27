//! 开关与铁塔车间：角钢轧制、冲孔、酸洗、热镀锌；断路器、互感器、保护继电器合成开关柜并做合闸试验。数值暂定。
//!
//! 一批 8 台柜子总有 1 台二次线接错，只是合不上闸，不损坏；拿去装配机返工。塔件在装配机里拼（厂内用掉的料不出厂）。

use mw_mod_plant::Module;

use super::{Plant, Step, Zone};

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];

const STEP: Step = Step {
    tier: 4,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "switchyard",
    terminal: "plant_terminal_switchyard",
    clean: 0,
    needs: &[],
    steps: &[
        Step {
            block: "angle_mill_t4",
            inputs: &[("plate_steel", 8)],
            outputs: &[("angle_blank", 8)],
            ms: 16000,
            power: 80,
            ..STEP
        },
        Step {
            block: "angle_punch_t4",
            inputs: &[("angle_blank", 8)],
            outputs: &[("angle_punched", 8), ("punch_offcut", 2)],
            ms: 16000,
            power: 60,
            ..STEP
        },
        Step {
            block: "angle_pickler_t4",
            inputs: &[("angle_punched", 8)],
            outputs: &[("angle_pickled", 8)],
            fluids_in: &[("sulfuric_acid", 200)],
            fluids_out: &[("spent_acid", 200)],
            ms: 20000,
            power: 20,
            ..STEP
        },
        Step {
            block: "galvanize_bath_t4",
            inputs: &[("angle_pickled", 8), ("ingot_zinc", 2), ("coal", 2)],
            outputs: &[("steel_galvanized", 8)],
            zone: Zone::Heat,
            ms: 24000,
            power: 40,
            ..STEP
        },
        Step {
            block: "breaker_bench_t4",
            inputs: &[("insulator", 4), ("wire", 16), ("plate_brass", 4)],
            outputs: &[("circuit_breaker", 2)],
            ms: 24000,
            power: 40,
            ..STEP
        },
        Step {
            block: "instr_winder_t4",
            inputs: &[
                ("transformer_core", 1),
                ("winding_copper", 2),
                ("insulating_varnish", 1),
            ],
            outputs: &[("instrument_xfmr", 4)],
            ms: 24000,
            power: 40,
            ..STEP
        },
        Step {
            block: "relay_bench_t4",
            inputs: &[("wire", 8), ("plate_brass", 2)],
            outputs: &[("protect_relay", 4)],
            ms: 20000,
            power: 20,
            ..STEP
        },
        Step {
            block: "cabinet_bench_t4",
            inputs: &[
                ("circuit_breaker", 2),
                ("instrument_xfmr", 4),
                ("protect_relay", 4),
                ("copper_busbar", 8),
                ("plate_steel", 8),
            ],
            outputs: &[("switch_cabinet_raw", 2)],
            ms: 32000,
            power: 60,
            ..STEP
        },
        Step {
            block: "cabinet_test_t4",
            inputs: &[("switch_cabinet_raw", 8)],
            outputs: &[("switch_cabinet", 7), ("switch_cabinet_miswired", 1)],
            ms: 40000,
            power: 80,
            ..STEP
        },
    ],
};
