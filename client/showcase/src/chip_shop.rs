//! 芯片车间样板：起步规模，每道工序一台，北排拉晶、切片、清洗、注入，南排镀膜、光刻、刻蚀。
//! 西边供多晶硅、掩模基板、氢气、蒸馏水和氧气，东边收裸片。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：多晶硅和掩模基板的抽屉柜，三只罐。
const SAND: Cell = [-4, 1, 2];
const MASKS: Cell = [-4, 1, 14];
const CRUCIBLES: Cell = [-4, 1, 12];
const HYDROGEN: Cell = [-4, 1, 4];
const WATER: Cell = [-4, 1, 6];
const OXYGEN: Cell = [-4, 1, 8];
const CHIPS: Cell = [43, 1, 9];

/// 芯片车间，在封装厂房南边。
pub const SAMPLE: Sample = Sample {
    id: "chip-shop",
    name: "芯片车间",
    title: "芯片车间，每道工序一台，芯片厂从这里起步",
    origin: BlockPos::new(640, 64, 130),
    print: "chip_shop",
    parts: &[
        (SAND, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (CRUCIBLES, "drawer_1"),
        ([-3, 1, 12], "pipe_t0"),
        ([-2, 1, 12], "pipe_t0"),
        ([-1, 1, 12], "pipe_t0"),
        (MASKS, "drawer_1"),
        ([-3, 1, 14], "pipe_t0"),
        ([-2, 1, 14], "pipe_t0"),
        ([-1, 1, 14], "pipe_t0"),
        (HYDROGEN, "tank_t2"),
        ([-3, 1, 4], "fluid_pipe_t0"),
        ([-2, 1, 4], "fluid_pipe_t0"),
        ([-1, 1, 4], "fluid_pipe_t0"),
        (WATER, "tank_t2"),
        ([-3, 1, 6], "fluid_pipe_t0"),
        ([-2, 1, 6], "fluid_pipe_t0"),
        ([-1, 1, 6], "fluid_pipe_t0"),
        (OXYGEN, "tank_t2"),
        ([-3, 1, 8], "fluid_pipe_t0"),
        ([-2, 1, 8], "fluid_pipe_t0"),
        ([-1, 1, 8], "fluid_pipe_t0"),
        ([41, 1, 9], "pipe_t0"),
        ([42, 1, 9], "pipe_t0"),
        // 出料口还会退回用脏的掩模版，抽屉柜只认一种会被占住，所以用箱子。
        (CHIPS, "chest"),
        ([41, 1, 2], "cable_t5"),
        ([42, 1, 2], "cable_t5"),
        ([43, 1, 2], "creative_source"),
        ([41, 1, 4], "cable_t5"),
        ([42, 1, 4], "cable_t5"),
        ([43, 1, 4], "creative_source"),
        ([41, 1, 6], "cable_t5"),
        ([42, 1, 6], "cable_t5"),
        ([43, 1, 6], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 14], [-2, 1, 14]),
        ([-3, 1, 12], [-2, 1, 12]),
        ([41, 1, 9], [42, 1, 9])],
    goods: &[
        (SAND, "polysilicon", 2_048),
        (CRUCIBLES, "quartz_crucible", 1_024),
        (MASKS, "mask_blank", 2_048),
    ],
    fluids: &[
        (HYDROGEN, "hydrogen", 80_000),
        (WATER, "distilled_water", 96_000),
        (OXYGEN, "oxygen", 80_000),
    ],
    product: (CHIPS, "chip_g2"),
    warm_ms: 300_000,
    views: "inside 642 4 139.5 90 -5 11\nlitho 660 3 137.5 150 -2 11\noutside 692 12 162 -45 -14 15.5\n",
};
