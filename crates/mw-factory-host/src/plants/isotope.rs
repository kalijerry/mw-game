//! 同位素车间：装靶、辐照、冷却、热室分离、屏蔽分装。数值暂定，出多少由 `mw-isotope` 算。
//!
//! 两条路：长寿命靶件成批进堆照孔道，慢、省电，冷却好了在普通热室分离；
//! 短寿命的示踪靶件在束流台上一次打一件，快、费电，不进水池，直接用重屏蔽热室，费铅。
//! 水池、热室和分装台要排成一条直线，料只朝一个方向走。

use mw_isotope::{cooling, irradiate, Irradiator, Product};
use mw_mod_plant::Module;

use super::{Plant, Step};

/// 堆照和水池冷却的时间。
const CORE_MS: u64 = 720_000;
const COOL_MS: u64 = 480_000;
/// 束流打一件示踪靶件的时间。
const BEAM_MS: u64 = 45_000;

/// `count` 件靶件冷却后在热室里分出几份，向下取整。
const fn separated(
    product: Product,
    by: Irradiator,
    time_ms: u64,
    cooled_ms: u64,
    shield: u8,
    count: u32,
) -> u32 {
    let target = irradiate(product, by, time_ms);
    count * cooling(target, cooled_ms, shield).product_permille / 1000
}

const HEAT_OUT: u32 = separated(Product::Heat, Irradiator::Reactor, CORE_MS, COOL_MS, 1, 8);
const GAUGE_OUT: u32 = separated(Product::Gauge, Irradiator::Reactor, CORE_MS, COOL_MS, 1, 8);
const TRACER_OUT: u32 = separated(Product::Tracer, Irradiator::Beam, BEAM_MS, 0, 3, 4);

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 热室带机械手，人不进去。
const HANDLED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Stage("iso_manipulator"),
];

const STEP: Step = Step {
    tier: 5,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "isotope",
    terminal: "plant_terminal_isotope",
    clean: 0,
    needs: &[],
    steps: &[
        Step {
            block: "iso_target_press",
            inputs: &[
                ("high_level_waste", 4),
                ("powder_cobalt", 4),
                ("plate_steel", 4),
            ],
            outputs: &[("iso_target", 16)],
            ms: 16_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "iso_core_channel",
            inputs: &[("iso_target", 16)],
            outputs: &[("iso_hot", 16)],
            ms: CORE_MS,
            power: 20,
            ..STEP
        },
        Step {
            block: "iso_beam_target",
            inputs: &[("salt", 1), ("plate_steel", 1)],
            outputs: &[("iso_hot_tracer", 1)],
            ms: BEAM_MS,
            power: Irradiator::Beam.power(),
            ..STEP
        },
        Step {
            block: "iso_pool",
            inputs: &[("iso_hot", 16)],
            outputs: &[("iso_cooled", 16)],
            ms: COOL_MS,
            power: 10,
            long: true,
            ..STEP
        },
        Step {
            block: "iso_hot_cell",
            inputs: &[("iso_cooled", 16)],
            outputs: &[
                ("iso_raw_heat", HEAT_OUT),
                ("iso_raw_gauge", GAUGE_OUT),
                ("high_level_waste", 1),
            ],
            ms: 24_000,
            power: 200,
            modules: HANDLED,
            long: true,
            ..STEP
        },
        Step {
            block: "iso_hot_cell_heavy",
            inputs: &[("iso_hot_tracer", 4), ("plate_lead", 1)],
            outputs: &[("tracer_vial", TRACER_OUT)],
            ms: 24_000,
            power: 400,
            modules: HANDLED,
            long: true,
            ..STEP
        },
        Step {
            block: "iso_dispenser",
            inputs: &[("iso_raw_heat", 2), ("iso_raw_gauge", 2), ("plate_lead", 2)],
            outputs: &[("iso_heat_source", 2), ("ndt_source", 2)],
            ms: 12_000,
            power: 60,
            modules: WIRED,
            long: true,
            ..STEP
        },
    ],
};
