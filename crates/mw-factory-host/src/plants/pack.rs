//! 封装厂：裸片焊上引线框，连线、塑封、切筋测试，成为成品芯片。数值都是暂定。
//!
//! 每代换一种工艺：二代打铜线再塑封，三代翻面直接焊上，四代两枚裸片叠成一枚。
//! 每行是一个工位的数，都要挨着控制柜和配电柜。

use mw_mod_plant::Module;

use super::{Goods, Plant, Step};

/// 贴片和键合怕灰，但比光刻宽松。
const CLEAN: u8 = 80;

const STEP: Step = Step {
    recipe: 1,
    tier: 5,
    power: 60,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "pack",
    terminal: "plant_terminal_pack",
    clean: CLEAN,
    needs: &[],
    steps: &[
        gauge("line_casing_t5", 5),
        gauge("line_casing_t6", 6),
        Step {
            block: "frame_stamper_t5",
            inputs: &[("copper_plate", 1)],
            outputs: &[("lead_frame", 8)],
            ms: 2_000,
            ..STEP
        },
        Step {
            block: "die_bonder_t5",
            inputs: &[("chip_g2", 4), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 20)],
            outputs: &[("ic_mounted", 4)],
            ms: 4_000,
            ..STEP
        },
        Step {
            block: "wire_bonder_t5",
            inputs: &[("ic_mounted", 4), ("wire", 1)],
            outputs: &[("ic_wired", 4)],
            ms: 6_000,
            ..STEP
        },
        Step {
            block: "mold_press_t5",
            inputs: &[("ic_wired", 8), ("sand", 1)],
            fluids_in: &[("naphtha", 100)],
            outputs: &[("ic_molded", 8)],
            ms: 6_000,
            ..STEP
        },
        Step {
            block: "trim_tester_t5",
            inputs: &[("ic_molded", 4)],
            outputs: &[("ic_g2", 4)],
            ms: 2_000,
            ..STEP
        },
        // 想要优选芯片就走老化再分选：比切筋测试慢，出三档。
        Step {
            block: "burn_in_oven_t5",
            inputs: &[("ic_molded", 16)],
            outputs: &[("ic_burned", 16)],
            ms: 24_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "chip_sorter_t5",
            inputs: &[("ic_burned", 16)],
            outputs: &[("ic_g2_prime", 4), ("ic_g2", 10), ("ic_g2_down", 2)],
            ms: 8_000,
            ..STEP
        },
        // 三、四代要分级也走老化和分选：同一台老化炉、分选机轮着做几代，换型要停一会儿。
        Step {
            block: "carrier_bonder_t6",
            inputs: &[("chip_g3", 4), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 40)],
            outputs: &[("ic_g3_raw", 4)],
            ms: 6_000,
            tier: 6,
            power: 120,
            ..STEP
        },
        Step {
            block: "carrier_bonder_t7",
            inputs: &[("chip_g4", 8), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 80)],
            outputs: &[("ic_g4_raw", 4)],
            ms: 8_000,
            tier: 7,
            power: 240,
            ..STEP
        },
        burn(&[("ic_g3_raw", 16)], &[("ic_g3_burned", 16)], 16),
        burn(&[("ic_g4_raw", 16)], &[("ic_g4_burned", 16)], 17),
        sort(&[("ic_g3_burned", 16)], G3_BINS, 16),
        sort(&[("ic_g4_burned", 16)], G4_BINS, 17),
        Step {
            block: "flip_bonder_t6",
            inputs: &[("chip_g3", 4), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 40)],
            outputs: &[("ic_g3", 4)],
            ms: 6_000,
            tier: 6,
            power: 120,
            ..STEP
        },
        Step {
            block: "stack_bonder_t7",
            inputs: &[("chip_g4", 8), ("lead_frame", 4)],
            fluids_in: &[("molten_tin", 80)],
            outputs: &[("ic_g4", 4)],
            ms: 8_000,
            tier: 7,
            power: 240,
            ..STEP
        },
    ],
};

const G3_BINS: Goods = &[("ic_g3_prime", 4), ("ic_g3", 10), ("ic_g3_down", 2)];
const G4_BINS: Goods = &[("ic_g4_prime", 4), ("ic_g4", 10), ("ic_g4_down", 2)];

/// 同一台老化炉做的另一代料；`recipe` 和别的代不重复。
const fn burn(inputs: Goods, outputs: Goods, recipe: u32) -> Step {
    Step {
        block: "burn_in_oven_t5",
        recipe,
        inputs,
        outputs,
        ms: 24_000,
        power: 80,
        ..STEP
    }
}

/// 同一台分选机做的另一代料。
const fn sort(inputs: Goods, outputs: Goods, recipe: u32) -> Step {
    Step {
        block: "chip_sorter_t5",
        recipe,
        inputs,
        outputs,
        ms: 8_000,
        ..STEP
    }
}

// 线外壳在封装厂里接控制柜和配电柜，作为总装检测工位。
const fn gauge(block: &'static str, tier: u8) -> Step {
    Step {
        block,
        tier,
        inputs: &[("bench_pending", 8)],
        outputs: &[("bench_pass", 8)],
        ms: 16_000,
        graded: true,
        precision: Some(tier),
        scrap: "bench_reject",
        ..STEP
    }
}
