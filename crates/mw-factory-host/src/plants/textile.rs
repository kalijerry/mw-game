//! 纺织厂房：梳棉、细纱、并捻、织布、漂白。数值都是暂定。
//!
//! 蒸汽时代的厂（三档）。梳棉到织布的机器由一根天轴带动，主格必须排在一条直线上，不在线上的停着。
//! 梳棉扬飞花，漂白机烧着开水，两样挨得太近梳棉机停着，所以染整要另起一头。进厂的是沤制纤维，
//! 中间料全留在厂里。
//!
//! 宽幅织机吃并纱前的粗纱：出布快一倍多，可是断头多，同样的纱少出一截，断下的短纱做纸浆。
//! 并过的线不断头，走窄幅动力织机出帆布。断掉多少按纱的等级写死，不随机。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step, Zone};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 3000;

/// 天轴带着的机器：三档，控制柜加配电柜。
const SHAFT: Step = Step {
    tier: 3,
    modules: &[Module::Control, Module::Power],
    long: true,
    ms: 8_000,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "textile",
    terminal: "plant_terminal_textile",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        // 比晾架上手梳多出两成条子，落下的短纤做纸浆。
        Step {
            block: "textile_card_t3",
            inputs: &[("retted_fiber", 8)],
            outputs: &[("carded_sliver", 10), ("wood_pulp", 1)],
            power: 20,
            zone: Zone::Dust,
            ..SHAFT
        },
        Step {
            block: "textile_frame_t3",
            inputs: &[("carded_sliver", 8)],
            outputs: &[("fine_yarn", 10)],
            power: 30,
            ..SHAFT
        },
        Step {
            block: "textile_doubler_t3",
            inputs: &[("fine_yarn", 8)],
            outputs: &[("ply_yarn", 9)],
            ms: 4_000,
            power: 15,
            ..SHAFT
        },
        Step {
            block: "textile_loom_t3",
            inputs: &[("ply_yarn", 8)],
            outputs: &[("canvas", 5)],
            power: 20,
            ..SHAFT
        },
        // 手织机三纱一布；宽幅机快，但二十四支粗纱只出七匹。
        Step {
            block: "textile_wide_loom_t3",
            inputs: &[("yarn", 24)],
            outputs: &[("cloth", 7), ("wood_pulp", 1)],
            power: 50,
            ..SHAFT
        },
        Step {
            block: "textile_bleach_vat_t3",
            inputs: &[("cloth", 8), ("ash_plant", 2)],
            fluids_in: &[("water", 500)],
            outputs: &[("bleached_cloth", 8)],
            fluids_out: &[("waste_water", 500)],
            power: 20,
            long: false,
            zone: Zone::Heat,
            ..SHAFT
        },
    ],
};
