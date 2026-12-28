//! 数据中心：主板、内存条、电源模块、冷板和钢板装成服务器，上架通电、液冷，整机先老化分级，热水进冷却塔凉下来再用。
//! 正在跑的机柜经汇聚交换机柜给库网供算力；换代的光互连机柜要接得上光纤才多给（见 `mw-mod-datacenter`）。
//! 数值都是暂定。
//!
//! 一台服务器在架上服役一段时间就报废，所以装配线要一直供着。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台精密空调管这么多格内部空间。
const CELLS_PER_HVAC: u64 = 2000;
/// 每块防静电地板管这么多格内部空间。
const CELLS_PER_TILE: u64 = 200;

/// 各行共有的部分：默认六档设备，一种方块一种配方，都要控制柜和配电柜。
const STEP: Step = Step {
    tier: 6,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "data",
    terminal: "plant_terminal_data",
    clean: 0,
    needs: &[
        Need {
            capability: Capability::Climate,
            amount: 1,
            per: Per::Cells(CELLS_PER_HVAC),
        },
        Need {
            capability: Capability::Antistatic,
            amount: 1,
            per: Per::Cells(CELLS_PER_TILE),
        },
    ],
    steps: &[
        Step {
            block: "dc_bench_t5",
            // 主板、内存、电源、冷板各走一条支路，在这里汇流。轻量版另有一步拼装的配方。
            inputs: &[
                ("server_mainboard", 1),
                ("memory_stick", 4),
                ("psu_module", 2),
                ("cold_plate", 2),
                ("plate_steel", 2),
            ],
            outputs: &[("server_bare", 1)],
            tier: 5,
            ms: 10_000,
            power: 60,
            ..STEP
        },
        // 智能时代的快装台：同样的料，快一倍。台子本身要钨件。
        Step {
            block: "dc_bench_t6",
            inputs: &[
                ("server_mainboard", 1),
                ("memory_stick", 4),
                ("psu_module", 2),
                ("cold_plate", 2),
                ("plate_steel", 2),
            ],
            outputs: &[("server_bare", 1)],
            ms: 5_000,
            power: 120,
            ..STEP
        },
        // 整机老化：八台一批满载烤机。工艺卡上的温度和节拍决定合格几台，没调过出七台；
        // 不合格的换内存回总装线，再进来重测。冷却水走机房同一套回路。
        Step {
            block: "dc_burnin_t5",
            tier: 5,
            inputs: &[("server_bare", 8)],
            fluids_in: &[("distilled_water", 8_000)],
            outputs: &[("server_node", 8)],
            fluids_out: &[("warm_water", 8_000)],
            ms: 120_000,
            power: 200,
            window: true,
            scrap: "server_reject",
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 调度型整机：多插一组内存，上调度机柜，算力少一半、订单调度路数多。
        Step {
            block: "dc_bench_sched",
            tier: 5,
            inputs: &[("server_node", 1), ("memory_stick", 4)],
            outputs: &[("server_node_sched", 1)],
            ms: 10_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "dc_rack_sched",
            tier: 5,
            inputs: &[("server_node_sched", 1)],
            outputs: &[("retired_server", 1)],
            fluids_in: &[("distilled_water", 4_000)],
            fluids_out: &[("warm_water", 4_000)],
            ms: 240_000,
            power: 160,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 加速型：合格整机换上十二层主板，内存、电源和冷板翻倍。算力加倍，电和水也加倍。
        Step {
            block: "dc_bench_accel",
            tier: 5,
            inputs: &[
                ("server_node", 1),
                ("accel_mainboard", 1),
                ("memory_stick", 4),
                ("psu_module", 2),
                ("cold_plate", 2),
            ],
            outputs: &[("server_node_accel", 1)],
            ms: 10_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "dc_rack_accel",
            tier: 5,
            inputs: &[("server_node_accel", 1)],
            outputs: &[("retired_server", 1)],
            fluids_in: &[("distilled_water", 8_000)],
            fluids_out: &[("warm_water", 8_000)],
            ms: 240_000,
            power: 440,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 风冷型：拆下冷板换鳍片，冷板回收。机柜不接水，但两侧要留风道。
        Step {
            block: "dc_bench_air",
            tier: 5,
            inputs: &[("server_node", 1), ("heatsink_fin", 2)],
            outputs: &[("server_node_air", 1), ("cold_plate", 2)],
            ms: 10_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "dc_rack_air",
            tier: 5,
            inputs: &[("server_node_air", 1)],
            outputs: &[("retired_server", 1)],
            ms: 240_000,
            power: 260,
            ..STEP
        },
        // 液冷泵用现成的泵组。
        Step {
            block: "dc_rack_t6",
            inputs: &[("server_node", 1)],
            outputs: &[("retired_server", 1)],
            fluids_in: &[("distilled_water", 4_000)],
            fluids_out: &[("warm_water", 4_000)],
            ms: 240_000,
            power: 200,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 换代：服务器插上光模块，上光互连机柜。耗电是普通机柜的三倍，冷却水两倍。
        Step {
            block: "dc_bench_optical",
            inputs: &[("server_node", 1), ("optical_module", 2)],
            outputs: &[("server_node_optical", 1)],
            ms: 10_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "dc_rack_optical",
            inputs: &[("server_node_optical", 1)],
            outputs: &[("retired_server", 1)],
            fluids_in: &[("distilled_water", 8_000)],
            fluids_out: &[("warm_water", 8_000)],
            ms: 240_000,
            power: 600,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 神经机架：训练成排产的处理器要一直供营养液、排废液，寿命到了换新的。算力和调度路数
        // 由 `mw-mod-bioprocess` 按数据链路和供养回路算。
        Step {
            block: "dc_rack_neural",
            inputs: &[("processor_schedule", 1)],
            fluids_in: &[("nutrient", 4_000)],
            fluids_out: &[("spent_broth", 4_000)],
            ms: 720_000,
            power: 40,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 预测维护机柜：柜里装着训练过的处理器提前发现故障苗头，一台服务器能多服役一倍。
        Step {
            block: "dc_rack_predictive",
            inputs: &[("server_node", 1)],
            outputs: &[("retired_server", 1)],
            fluids_in: &[("distilled_water", 8_000), ("nutrient", 500)],
            fluids_out: &[("warm_water", 8_000)],
            ms: 480_000,
            power: 220,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 蒸发掉的一成要从外面补。
        Step {
            block: "dc_tower_t6",
            fluids_in: &[("warm_water", 1_000)],
            fluids_out: &[("distilled_water", 900)],
            ms: 4_000,
            power: 40,
            ..STEP
        },
    ],
};
