//! 火箭厂：焊贮箱、装发动机、试车、对接箭体，另做采集卫星，最后在总装塔里立着装成火箭。数值都是暂定。
//!
//! 六档出一次性火箭。小的探空火箭少两道工序，车间里就能做。七档换一条路：贮箱用金属粉整体打印，
//! 助推级飞完落回发射台，翻修后再装一枚，每趟只新做上面一级。发射不归厂房，归发射场（`launch`）。
//! 每行是一个工位的数，都要挨着控制柜和配电柜。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 卫星和贮箱怕灰，比屏幕要求低。
const CLEAN: u8 = 60;
/// 每台排风扇管这么多格内部空间：试车有尾气。总装塔很高，空间大半是空的。
const CELLS_PER_FAN: u64 = 8000;

/// 自己上料的工位。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 另加上下料台：要吊大件的工位。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];

const STEP: Step = Step {
    tier: 6,
    modules: FED,
    ..Step::EMPTY
};

/// 七档共有的部分。
const NEXT: Step = Step { tier: 7, ..STEP };

pub(super) const PLANT: Plant = Plant {
    name: "rocket",
    terminal: "plant_terminal_rocket",
    clean: CLEAN,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "rk_tank_welder_t6",
            inputs: &[("plate_aluminum", 16), ("plate_titanium", 4)],
            outputs: &[("rocket_tank", 1)],
            ms: 16_000,
            power: 400,
            ..STEP
        },
        Step {
            block: "rk_engine_bench_t6",
            inputs: &[("plate_titanium", 8), ("copper_plate", 8), ("ic_g3", 1)],
            outputs: &[("rocket_engine_raw", 1)],
            ms: 16_000,
            power: 200,
            ..STEP
        },
        // 每台发动机都要点着烧一回才准上箭。
        Step {
            block: "rk_test_stand_t6",
            inputs: &[("rocket_engine_raw", 1)],
            fluids_in: &[("fuel_oil", 500), ("oxygen", 1_000)],
            outputs: &[("rocket_engine", 1)],
            ms: 12_000,
            power: 120,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "rk_stage_line_t6",
            inputs: &[("rocket_tank", 2), ("rocket_engine", 1), ("plate_steel", 4)],
            outputs: &[("rocket_stage", 1)],
            ms: 24_000,
            power: 300,
            ..STEP
        },
        Step {
            block: "rk_sounding_bench_t6",
            inputs: &[("rocket_tank", 1), ("rocket_engine", 1), ("ic_g3", 1)],
            outputs: &[("rocket_sounding", 1)],
            ms: 24_000,
            power: 120,
            ..STEP
        },
        // 太阳翼、电池和收集器。
        Step {
            block: "rk_sat_bench_t6",
            inputs: &[
                ("pv_cell_fine", 16),
                ("battery_pack_t2", 1),
                ("ic_g3", 4),
                ("plate_aluminum", 8),
            ],
            outputs: &[("collector_satellite", 1)],
            ms: 48_000,
            power: 160,
            ..STEP
        },
        // 两级箭体立着摞起来，卫星装在顶上，最后扣整流罩。
        Step {
            block: "rk_stack_tower_t6",
            inputs: &[
                ("rocket_stage", 2),
                ("collector_satellite", 1),
                ("plate_aluminum", 8),
            ],
            outputs: &[("rocket_carrier", 1)],
            ms: 60_000,
            power: 400,
            ..STEP
        },
        Step {
            block: "rk_propellant_rack_t6",
            fluids_in: &[("hydrogen", 500), ("oxygen", 1_000)],
            outputs: &[("propellant_can", 4)],
            ms: 4_000,
            power: 200,
            modules: WIRED,
            ..STEP
        },
        // 七档：贮箱不再拼焊，用金属粉一圈圈打出来，不用钛板。
        Step {
            block: "rk_tank_printer_t7",
            inputs: &[("powder_aluminum", 12), ("powder_carbon", 4)],
            outputs: &[("rocket_tank_printed", 1)],
            ms: 24_000,
            power: 1_200,
            ..NEXT
        },
        Step {
            block: "rk_booster_line_t7",
            inputs: &[
                ("rocket_tank_printed", 2),
                ("rocket_engine", 4),
                ("gear_titanium", 8),
            ],
            outputs: &[("rocket_booster", 1)],
            ms: 48_000,
            power: 600,
            ..NEXT
        },
        // 飞回来的助推级洗掉积碳、换隔热层，接着用。
        Step {
            block: "rk_refurb_t7",
            inputs: &[("rocket_booster_used", 1), ("powder_carbon", 4)],
            fluids_in: &[("solvent", 500)],
            fluids_out: &[("waste_solvent", 500)],
            outputs: &[("rocket_booster", 1)],
            ms: 48_000,
            power: 300,
            ..NEXT
        },
        Step {
            block: "rk_stack_tower_t7",
            inputs: &[
                ("rocket_booster", 1),
                ("rocket_stage", 1),
                ("collector_satellite", 1),
            ],
            outputs: &[("rocket_reusable", 1)],
            ms: 40_000,
            power: 800,
            ..NEXT
        },
    ],
};
