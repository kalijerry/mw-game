//! 传动总装厂：锻造、热处理、齿轮、箱体、总装、跑合，各支路在一座厂房里按节拍汇到总装。
//! 数值都是暂定。
//!
//! 电气时代的厂（四档），和单机工序用同一批料。哪条支路慢就给哪条加机台。
//! 模锻压力机震地：齿轮加工中心和跑合台要离它至少十格。减速箱装配和总装是长件工位，要排成一条直线。

use mw_mod_plant::Module;

use super::step::Zone;
use super::{Plant, Step};

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 炉子要加热炉段。
const HOT: &[Module] = &[Module::Control, Module::Power, Module::Furnace];

const STEP: Step = Step {
    tier: 4,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "driveline",
    terminal: "plant_terminal_driveline",
    clean: 0,
    needs: &[],
    steps: &[
        Step {
            block: "dl_billet_furnace_t4",
            inputs: &[("ingot_steel", 16)],
            outputs: &[("hot_billet", 16)],
            ms: 16_000,
            power: 120,
            modules: HOT,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "dl_forge_press_t4",
            inputs: &[("hot_billet", 16), ("forging_die", 1)],
            outputs: &[("forging_steel", 16), ("forging_flash", 2)],
            ms: 8_000,
            power: 160,
            zone: Zone::Press,
            ..STEP
        },
        Step {
            block: "dl_temper_line_t4",
            inputs: &[("forging_steel", 8)],
            fluids_in: &[("quench_oil", 1_000)],
            outputs: &[("shaft_tempered", 8)],
            fluids_out: &[("spent_quench_oil", 1_000)],
            ms: 32_000,
            power: 120,
            modules: HOT,
            zone: Zone::Heat,
            ..STEP
        },
        Step {
            block: "dl_gear_center_t4",
            inputs: &[("forging_steel", 8), ("coke", 4)],
            fluids_in: &[("quench_oil", 1_000), ("cutting_coolant", 500)],
            outputs: &[("gear_ground", 8), ("mixed_chips", 2)],
            fluids_out: &[("spent_quench_oil", 1_000), ("dirty_coolant", 500)],
            ms: 64_000,
            power: 200,
            zone: Zone::Precision,
            ..STEP
        },
        Step {
            block: "dl_box_cell_t4",
            inputs: &[
                ("housing_machined", 2),
                ("gear_ground", 4),
                ("shaft_tempered", 4),
                ("ball_bearing", 8),
                ("rubber_gasket", 2),
            ],
            outputs: &[("gearbox_t4", 2)],
            ms: 16_000,
            power: 80,
            long: true,
            ..STEP
        },
        Step {
            block: "dl_drive_line_t4",
            inputs: &[
                ("drive_t3", 2),
                ("motor_constant", 2),
                ("gearbox_t4", 2),
                ("coupling_t4", 2),
                ("brake_t4", 2),
                ("lubricating_grease", 2),
            ],
            outputs: &[("drive_t4", 2)],
            ms: 16_000,
            power: 80,
            long: true,
            ..STEP
        },
        // 跑合台八件出七件优级、一件普通，和四档单机台一样。
        Step {
            block: "dl_run_in_t4",
            inputs: &[("drive_blank_t5", 8), ("lubricating_grease", 2)],
            outputs: &[("drive_t5_prime", 7), ("drive_t5", 1)],
            ms: 32_000,
            power: 120,
            zone: Zone::Precision,
            ..STEP
        },
    ],
};
