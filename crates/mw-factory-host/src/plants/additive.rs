//! 增材车间：气雾化 → 筛分 → 打印 → 热等静压 → 断层扫描。
//!
//! 细粉打得精、粗粉打得快；镍合金的旧粉可以回筛（有损耗），也可以掺进粗粉接着用（出坯少）。
//! 筛粉和掺粉的工位离熔炼、热压设备太近会停机。

use super::{Module, Plant, Step, Zone};

const CLEAN: u8 = 80;
const WIRED: &[Module] = &[Module::Control, Module::Power];
const MELT: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Furnace,
    Module::Pump,
];
const BOXED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Stage("am_inert_station"),
];
const PRESSED: &[Module] = &[Module::Control, Module::Power, Module::Pump, Module::Cooler];

const STEP: Step = Step {
    tier: 6,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "additive",
    terminal: "plant_terminal_additive",
    clean: CLEAN,
    needs: &[],
    steps: &[
        Step {
            block: "am_atomizer_ti",
            inputs: &[("titanium_sponge", 8)],
            fluids_in: &[("argon", 2_000)],
            outputs: &[("am_raw_ti", 8)],
            ms: 16_000,
            power: 300,
            modules: MELT,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_atomizer_ni",
            inputs: &[("superalloy_ingot", 8)],
            fluids_in: &[("argon", 500), ("nitrogen", 500)],
            outputs: &[("am_raw_ni", 8)],
            ms: 16_000,
            power: 300,
            modules: MELT,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_atomizer_al",
            inputs: &[("ingot_aluminum", 8)],
            fluids_in: &[("nitrogen", 2_000)],
            outputs: &[("am_raw_al", 8)],
            ms: 16_000,
            power: 300,
            modules: MELT,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_sieve_ti",
            inputs: &[("am_raw_ti", 8)],
            outputs: &[
                ("am_fine_ti", 3),
                ("am_coarse_ti", 4),
                ("titanium_sponge", 1),
            ],
            ms: 8_000,
            power: 60,
            modules: BOXED,
            zone: Zone::Dust,
            ..STEP
        },
        Step {
            block: "am_sieve_ni",
            inputs: &[("am_raw_ni", 8)],
            outputs: &[("am_fine_ni", 3), ("am_coarse_ni", 4), ("gating_scrap", 1)],
            ms: 8_000,
            power: 60,
            modules: BOXED,
            zone: Zone::Dust,
            ..STEP
        },
        Step {
            block: "am_sieve_al",
            inputs: &[("am_raw_al", 8)],
            outputs: &[
                ("am_fine_al", 3),
                ("am_coarse_al", 4),
                ("ingot_aluminum", 1),
            ],
            ms: 8_000,
            power: 60,
            modules: BOXED,
            zone: Zone::Dust,
            ..STEP
        },
        Step {
            block: "am_recover_ni",
            inputs: &[("am_used_ni", 8)],
            outputs: &[("am_fine_ni", 5), ("gating_scrap", 1)],
            ms: 8_000,
            power: 60,
            modules: BOXED,
            zone: Zone::Dust,
            ..STEP
        },
        Step {
            block: "am_recover_ti",
            inputs: &[("am_used_ti", 8)],
            outputs: &[("am_fine_ti", 2), ("am_coarse_ti", 4)],
            ms: 8_000,
            power: 60,
            modules: BOXED,
            zone: Zone::Dust,
            ..STEP
        },
        Step {
            block: "am_blender_ni",
            inputs: &[("am_used_ni", 4), ("am_coarse_ni", 4)],
            outputs: &[("am_aged_ni", 8)],
            ms: 8_000,
            power: 40,
            modules: BOXED,
            zone: Zone::Dust,
            ..STEP
        },
        Step {
            block: "am_print_blade",
            inputs: &[("am_fine_ni", 6)],
            outputs: &[("am_green_blade", 4), ("am_used_ni", 2)],
            ms: 60_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_blade_aged",
            inputs: &[("am_aged_ni", 8)],
            outputs: &[("am_green_blade", 3), ("am_used_ni", 2)],
            ms: 48_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_injector",
            inputs: &[("am_fine_ni", 8)],
            outputs: &[("am_green_injector", 1), ("am_used_ni", 3)],
            ms: 80_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_exchanger",
            inputs: &[("am_fine_al", 6)],
            outputs: &[("am_green_exchanger", 2)],
            ms: 48_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_exchanger_fast",
            inputs: &[("am_coarse_al", 9)],
            outputs: &[("am_green_exchanger", 2)],
            ms: 20_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_shell",
            inputs: &[("am_fine_ti", 6)],
            outputs: &[("am_green_shell", 4), ("am_used_ti", 2)],
            ms: 48_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_shell_fast",
            inputs: &[("am_coarse_ti", 8)],
            outputs: &[("am_green_shell", 4), ("am_used_ti", 2)],
            ms: 24_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_print_gear",
            inputs: &[("am_coarse_ti", 4)],
            outputs: &[("gear_titanium", 4), ("am_used_ti", 1)],
            ms: 16_000,
            power: 120,
            modules: BOXED,
            ..STEP
        },
        Step {
            block: "am_hip_blade",
            inputs: &[("am_green_blade", 8)],
            fluids_in: &[("argon", 1_000)],
            outputs: &[("am_dense_blade", 8)],
            ms: 64_000,
            power: 500,
            modules: PRESSED,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_hip_injector",
            inputs: &[("am_green_injector", 2)],
            fluids_in: &[("argon", 1_000)],
            outputs: &[("am_dense_injector", 2)],
            ms: 64_000,
            power: 500,
            modules: PRESSED,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_hip_exchanger",
            inputs: &[("am_green_exchanger", 4)],
            fluids_in: &[("argon", 1_000)],
            outputs: &[("am_dense_exchanger", 4)],
            ms: 64_000,
            power: 500,
            modules: PRESSED,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_hip_shell",
            inputs: &[("am_green_shell", 8)],
            fluids_in: &[("argon", 1_000)],
            outputs: &[("am_dense_shell", 8)],
            ms: 64_000,
            power: 500,
            modules: PRESSED,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "am_scan_blade",
            inputs: &[("am_dense_blade", 8)],
            outputs: &[("turbine_blade", 8)],
            ms: 8_000,
            power: 60,
            modules: WIRED,
            graded: true,
            scrap: "gating_scrap",
            ..STEP
        },
        Step {
            block: "am_scan_injector",
            inputs: &[("am_dense_injector", 2)],
            outputs: &[("am_injector", 2)],
            ms: 8_000,
            power: 60,
            modules: WIRED,
            graded: true,
            scrap: "gating_scrap",
            ..STEP
        },
        Step {
            block: "am_scan_exchanger",
            inputs: &[("am_dense_exchanger", 4)],
            outputs: &[("am_exchanger", 4)],
            ms: 8_000,
            power: 60,
            modules: WIRED,
            graded: true,
            scrap: "ingot_aluminum",
            ..STEP
        },
        Step {
            block: "am_scan_shell",
            inputs: &[("am_dense_shell", 8)],
            outputs: &[("am_joint_shell", 8)],
            ms: 8_000,
            power: 60,
            modules: WIRED,
            graded: true,
            scrap: "titanium_sponge",
            ..STEP
        },
    ],
};
