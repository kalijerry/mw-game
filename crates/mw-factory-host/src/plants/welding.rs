//! 焊接厂：备坡口、做焊材、预热和热处理、按焊法施焊、分级探伤、刨开补焊。数值都是暂定。
//!
//! 电气时代的厂（四档）。走哪条路决定焊缝能放行到哪一级：冷焊只能抽检，当普通构件用；
//! 预热加热处理过的厚板经超声全检才算一级承压焊缝。探伤的合格数按固定比例算，不掷骰子。
//! 铣边、埋弧焊和超声扫查做长直缝，要排成一条直线；射线室会停在离别的工位太近的地方。

use mw_mod_plant::Module;

use super::{Plant, Step};

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 炉子要加热炉段。
const HOT: &[Module] = &[Module::Control, Module::Power, Module::Furnace];
/// 射线室要铅屏。
const SHIELDED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Stage("weld_lead_screen"),
];

const STEP: Step = Step {
    tier: 4,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "welding",
    terminal: "plant_terminal_welding",
    clean: 0,
    needs: &[],
    steps: &[
        // 备料。
        Step {
            block: "weld_bevel_mill_t4",
            inputs: &[("plate_steel", 16)],
            outputs: &[("prep_thick", 2)],
            ms: 8_000,
            power: 80,
            long: true,
            ..STEP
        },
        Step {
            block: "weld_shear_t4",
            inputs: &[("plate_steel", 4)],
            outputs: &[("prep_plate", 2)],
            ms: 4_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "weld_pipe_beveler_t4",
            inputs: &[("plate_stainless", 4), ("pipe", 4)],
            outputs: &[("prep_pipe", 2)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        // 焊材。
        Step {
            block: "weld_coater_t4",
            inputs: &[("rod_steel", 4), ("clay", 2), ("limestone", 1)],
            outputs: &[("electrode_wet", 16)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "weld_oven_t4",
            inputs: &[("electrode_wet", 16)],
            outputs: &[("stick_electrode", 16)],
            ms: 16_000,
            power: 60,
            modules: HOT,
            ..STEP
        },
        Step {
            block: "weld_wire_drawer_t4",
            inputs: &[("rod_steel", 4)],
            outputs: &[("welding_wire", 8)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "weld_flux_mixer_t4",
            inputs: &[("slag", 4), ("limestone", 2), ("sand", 2)],
            outputs: &[("saw_flux", 8)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "weld_co2_t4",
            inputs: &[("coke", 1)],
            fluids_out: &[("carbon_dioxide", 2_000)],
            ms: 8_000,
            power: 40,
            modules: HOT,
            ..STEP
        },
        Step {
            block: "weld_stub_t4",
            inputs: &[("electrode_stub", 16)],
            outputs: &[("iron_dust", 2)],
            ms: 8_000,
            power: 80,
            modules: HOT,
            ..STEP
        },
        // 预热、施焊、焊后热处理。
        Step {
            block: "weld_preheat_t4",
            inputs: &[("prep_thick", 2)],
            outputs: &[("prep_hot", 2)],
            ms: 8_000,
            power: 120,
            modules: HOT,
            ..STEP
        },
        Step {
            block: "weld_arc_t4",
            inputs: &[("prep_hot", 1), ("stick_electrode", 4)],
            outputs: &[("weld_thick_hot", 1), ("electrode_stub", 4)],
            ms: 16_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "weld_arc_cold_t4",
            inputs: &[("prep_thick", 1), ("stick_electrode", 4)],
            outputs: &[("weld_rough", 1), ("electrode_stub", 4)],
            ms: 12_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "weld_saw_t4",
            inputs: &[("prep_hot", 4), ("welding_wire", 4), ("saw_flux", 4)],
            outputs: &[("weld_thick_hot", 4), ("slag", 2)],
            ms: 16_000,
            power: 240,
            long: true,
            ..STEP
        },
        Step {
            block: "weld_mig_t4",
            inputs: &[("prep_plate", 2), ("welding_wire", 1)],
            fluids_in: &[("carbon_dioxide", 500)],
            outputs: &[("weld_plate", 2)],
            ms: 8_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "weld_tig_t4",
            inputs: &[("prep_pipe", 2), ("welding_wire", 1)],
            fluids_in: &[("argon", 500)],
            outputs: &[("weld_pipe", 2)],
            ms: 16_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "weld_anneal_t4",
            inputs: &[("weld_thick_hot", 2)],
            outputs: &[("weld_thick", 2)],
            ms: 16_000,
            power: 120,
            modules: HOT,
            ..STEP
        },
        // 探伤。抽检快、只放行普通件；全检慢、出一级件，但会退回次品。
        Step {
            block: "weld_sample_t4",
            inputs: &[("weld_rough", 8)],
            outputs: &[("welded_member", 8)],
            ms: 8_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "weld_dye_t4",
            inputs: &[("weld_plate", 8), ("dye_red", 1)],
            outputs: &[("sound_plate", 7), ("flawed_plate_weld", 1)],
            ms: 24_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "weld_ut_t4",
            inputs: &[("weld_thick", 8)],
            outputs: &[("pressure_weld", 7), ("flawed_thick_weld", 1)],
            ms: 32_000,
            power: 60,
            long: true,
            ..STEP
        },
        Step {
            block: "weld_rt_t4",
            inputs: &[("weld_pipe", 4)],
            outputs: &[("sound_pipe", 3), ("flawed_pipe_weld", 1)],
            ms: 32_000,
            power: 160,
            modules: SHIELDED,
            isolated: true,
            ..STEP
        },
        // 胶片比荧光屏看得清，不把好管口误判成缺陷，返修少一半；要耗胶片和定影液，废液回收银。
        Step {
            block: "weld_film_t4",
            inputs: &[("weld_pipe", 8), ("xray_film", 2)],
            fluids_in: &[("fixer", 500)],
            outputs: &[("sound_pipe", 7), ("flawed_pipe_weld", 1)],
            fluids_out: &[("spent_fixer", 500)],
            ms: 64_000,
            power: 160,
            modules: SHIELDED,
            isolated: true,
            ..STEP
        },
        // 用密封射线源的探伤室：省电，一只源照完一批，冲洗一炉久一倍。
        Step {
            block: "weld_rt_source_t4",
            inputs: &[("weld_pipe", 16), ("ndt_source", 1)],
            outputs: &[("sound_pipe", 12), ("flawed_pipe_weld", 4)],
            ms: 256_000,
            power: 20,
            modules: SHIELDED,
            isolated: true,
            ..STEP
        },
        // 返修：刨开补焊，回到原来那道探伤前面再过一遍。
        Step {
            block: "weld_repair_thick_t4",
            inputs: &[("flawed_thick_weld", 1), ("stick_electrode", 2)],
            outputs: &[("weld_thick_hot", 1), ("electrode_stub", 2)],
            ms: 16_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "weld_repair_thin_t4",
            inputs: &[("flawed_plate_weld", 1), ("welding_wire", 1)],
            outputs: &[("weld_plate", 1)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "weld_repair_pipe_t4",
            inputs: &[("flawed_pipe_weld", 1), ("welding_wire", 1)],
            fluids_in: &[("argon", 250)],
            outputs: &[("weld_pipe", 1)],
            ms: 16_000,
            power: 80,
            ..STEP
        },
    ],
};
