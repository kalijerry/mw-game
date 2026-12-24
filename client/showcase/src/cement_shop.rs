//! 水泥车间样板：照“水泥车间”图纸搭，西边五只抽屉柜供石灰岩、黏土、煤、沙和碎石，东边出混凝土。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const LIMESTONE: Cell = [-4, 1, 2];
const CLAY: Cell = [-4, 1, 4];
const COAL: Cell = [-4, 1, 6];
const SAND: Cell = [-4, 1, 8];
const COBBLE: Cell = [-4, 1, 10];
/// 东墙外收混凝土的四格柜。
const CONCRETE: Cell = [37, 1, 30];

/// 水泥车间。
pub const SAMPLE: Sample = Sample {
    id: "cement-shop",
    name: "水泥车间",
    title: "石灰岩和黏土磨细进两座回转窑，出来的水泥就地浇成混凝土",
    origin: BlockPos::new(1200, 64, 300),
    print: "cement_shop",
    parts: &[
        (LIMESTONE, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (CLAY, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (COAL, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (SAND, "drawer_1"),
        ([-3, 1, 8], "pipe_t0"),
        ([-2, 1, 8], "pipe_t0"),
        ([-1, 1, 8], "pipe_t0"),
        (COBBLE, "drawer_1"),
        ([-3, 1, 10], "pipe_t0"),
        ([-2, 1, 10], "pipe_t0"),
        ([-1, 1, 10], "pipe_t0"),
        ([35, 1, 30], "pipe_t0"),
        ([36, 1, 30], "pipe_t0"),
        (CONCRETE, "drawer_4"),
        ([35, 1, 2], "cable_t4"),
        ([36, 1, 2], "cable_t4"),
        ([37, 1, 2], "creative_source"),
        ([35, 1, 4], "cable_t4"),
        ([36, 1, 4], "cable_t4"),
        ([37, 1, 4], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([-3, 1, 8], [-2, 1, 8]),
        ([-3, 1, 10], [-2, 1, 10]),
        ([35, 1, 30], [36, 1, 30]),
    ],
    goods: &[
        (LIMESTONE, "limestone", 2048),
        (CLAY, "clay", 768),
        (COAL, "coal", 768),
        (SAND, "sand", 1024),
        (COBBLE, "cobble", 1024),
    ],
    fluids: &[],
    product: (CONCRETE, "concrete"),
    warm_ms: 200_000,
    views: "inside 1203 5 312 70 -12 11\n",
};
