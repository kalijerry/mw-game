//! 萃取平台的两件设备（数量暂定）。级数规则在 [`crate::extraction`]，工序在 `data/extraction_chem.json`。

use crate::whole_machines::{Entry, Good, Topic, Use};

const MACHINES: [Entry; 2] = [
    (
        "extraction_head",
        "萃取线头槽",
        &[
            ("plate_steel", 24),
            ("gear_steel", 8),
            ("control_board_t4", 2),
        ],
    ),
    (
        "settler_stage",
        "混合澄清槽",
        &[("plate_steel", 4), ("plate_rubber", 2), ("linkage", 1)],
    ),
];

const GOODS: [Good; 0] = [];
const USES: [Use; 0] = [];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
