//! 机器人厂：铜线绕成电机，配上减速器装成关节，再加感知头、电池和外壳总装，调试过才出厂。数值都是暂定。
//!
//! 出两种机器人：会飞的搬运机和走履带的施工机，放进工程仓就归指挥台派活。六档的关节是电机加减速器；
//! 七档换工艺：铜箔直接印成扁平线圈，做成不要减速器的直驱关节，少两道工序。
//! 芯片正路来自封装厂，没建时用手装台拿六档控制板慢慢做感知头。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每块防静电地板管这么多格内部空间，和数据中心一样。
const CELLS_PER_TILE: u64 = 200;

/// 控制柜加配电柜。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 另加上下料台：要人添料的台子。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];

const STEP: Step = Step {
    tier: 6,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "robot",
    terminal: "plant_terminal_robot",
    clean: 0,
    needs: &[Need {
        capability: Capability::Antistatic,
        amount: 1,
        per: Per::Cells(CELLS_PER_TILE),
    }],
    steps: &[
        Step {
            block: "rb_winder_t6",
            inputs: &[("wire", 16), ("plate_steel", 2)],
            outputs: &[("servo_motor", 4)],
            ms: 8_000,
            power: 90,
            modules: FED,
            ..STEP
        },
        Step {
            block: "rb_reducer_bench_t6",
            inputs: &[("gear_steel", 8), ("rod_steel", 2)],
            outputs: &[("joint_reducer", 4)],
            ms: 8_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "rb_joint_line_t6",
            inputs: &[
                ("servo_motor", 4),
                ("joint_reducer", 4),
                ("plate_aluminum", 2),
                ("control_board_t5", 1),
            ],
            outputs: &[("joint_module", 4)],
            ms: 8_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "rb_head_bench_t6",
            inputs: &[("ic_g3", 1), ("glass", 2), ("plate_plastic", 1)],
            outputs: &[("sensor_head", 2)],
            ms: 8_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        // 没有封装厂的芯片时的替代，故意贵得多、慢得多。
        Step {
            block: "rb_head_hand_t6",
            inputs: &[("control_board_t6", 1), ("glass", 2), ("plate_plastic", 1)],
            outputs: &[("sensor_head", 2)],
            ms: 32_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        // 四条旋翼臂加两只抓手。
        Step {
            block: "rb_carrier_line_t6",
            inputs: &[
                ("joint_module", 6),
                ("sensor_head", 1),
                ("battery_pack_t2", 1),
                ("plate_aluminum", 6),
            ],
            outputs: &[("carrier_untested", 1)],
            ms: 16_000,
            power: 160,
            modules: FED,
            ..STEP
        },
        // 履带底盘四个驱动关节，两条各六关节的臂。
        Step {
            block: "rb_builder_line_t6",
            inputs: &[
                ("joint_module", 16),
                ("sensor_head", 1),
                ("battery_pack_t2", 2),
                ("plate_steel", 8),
            ],
            outputs: &[("builder_untested", 1)],
            ms: 32_000,
            power: 200,
            modules: FED,
            ..STEP
        },
        Step {
            block: "rb_carrier_cage_t6",
            inputs: &[("carrier_untested", 1)],
            outputs: &[("robot_carrier", 1)],
            ms: 16_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "rb_builder_course_t6",
            inputs: &[("builder_untested", 1)],
            outputs: &[("robot_builder", 1)],
            ms: 24_000,
            power: 80,
            ..STEP
        },
        // 七档：线圈印在薄板上，力矩够大，不要减速器。
        Step {
            block: "rb_coil_printer_t7",
            tier: 7,
            inputs: &[("copper_foil", 4), ("resin", 1)],
            outputs: &[("flat_coil", 8)],
            ms: 8_000,
            power: 240,
            ..STEP
        },
        Step {
            block: "rb_direct_joint_t7",
            tier: 7,
            inputs: &[("flat_coil", 8), ("plate_aluminum", 2), ("ic_g3", 1)],
            outputs: &[("joint_module", 8)],
            ms: 8_000,
            power: 200,
            modules: FED,
            ..STEP
        },
    ],
};
