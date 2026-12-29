//! 工艺结构宿主契约（#6051）的最小样例控制器（数量暂定）。
//!
//! 搭配现有 `shell_t1..t7`、`port_item_in`、`port_item_out`、`port_fluid_in_t1..t7`、
//! `port_fluid_out_t1..t7`、`port_energy_t1..t7`、`port_supply` 即可搭成样例工艺多方块，
//! 全部部件在生存模式下可从矿石做出。

use crate::whole_machines::{Entry, Topic};

const MACHINES: [Entry; 1] = [(
    "process_sample_ctrl",
    "工艺样例控制器",
    &[("shell_t1", 1), ("iron_plate", 2)],
)];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
