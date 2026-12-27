//! 厂房终端页面上调参台的按钮：键和 `mw_mod_plant::BenchOp` 互相对应。

use mw_mod_plant::{BenchOp, BenchView};
use mw_process_window::Goal;
use mw_world::BlockPos;

use crate::state::FactoryState;

/// 按钮键对应的操作；不是调参台的按钮为 `None`。
pub(crate) fn bench_op(key: &str) -> Option<BenchOp> {
    let turn = |axis, up| Some(BenchOp::Turn { axis, up });
    match key.strip_prefix("proc_")? {
        "next" => Some(BenchOp::Next),
        "temp_up" => turn(0, true),
        "temp_down" => turn(0, false),
        "takt_up" => turn(1, true),
        "takt_down" => turn(1, false),
        "feed_up" => turn(2, true),
        "feed_down" => turn(2, false),
        "trial" => Some(BenchOp::Trial),
        "fix_speed" => Some(BenchOp::Fix(Goal::Speed)),
        "fix_material" => Some(BenchOp::Fix(Goal::Material)),
        "fix_power" => Some(BenchOp::Fix(Goal::Power)),
        _ => None,
    }
}

impl FactoryState {
    /// `terminal` 处厂房终端的调参台。
    pub fn process_bench(&self, terminal: BlockPos) -> Option<BenchView> {
        self.plant.site.bench(terminal)
    }
}
