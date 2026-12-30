//! 地壳萃取塔的独立部件。三个口位沿用工艺结构的库存和管线接口。

use crate::whole_machines::{Entry, Topic};

const PARTS: [Entry; 3] = [
    (
        "extractor_controller",
        "地壳萃取塔控制器",
        &[
            ("control_board_t7", 4),
            ("catalyst_alloy_ingot", 4),
            ("shell_t7", 2),
        ],
    ),
    (
        "extractor_casing_t6",
        "萃取塔塔架节",
        &[
            ("plate_platinum", 3),
            ("plate_tungsten", 1),
            ("gear_platinum", 2),
            ("shell_t7", 1),
        ],
    ),
    (
        "extractor_drill_head",
        "萃取塔钻头模块",
        &[
            ("gear_platinum", 4),
            ("catalyst_alloy_ingot", 2),
            ("shell_t7", 1),
        ],
    ),
];

pub(crate) const TOPIC: Topic = Topic {
    machines: &PARTS,
    goods: &[],
    uses: &[],
};
