//! 过程调节器的窗口：三个旋钮，标题写着现在调得怎么样。

use super::{number, FormTarget};
use crate::voxel_ui::VoxelUi;
use mw_play::sorter_api::cover::{parse_regulate, RegulationView, REGULATE_MAX};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 没拧过时旋钮摆在中间。
const MIDDLE: [u8; 3] = [5; 3];
const KNOBS: [&str; 3] = [
    "ui.regulator.gain",
    "ui.regulator.integral",
    "ui.regulator.damping",
];

/// 标题：旁边是哪类工艺、波动多大、结果怎样。
fn title(view: Option<RegulationView>) -> String {
    let Some(process) = view.and_then(|v| v.process) else {
        return tr("ui.regulator.no_machine");
    };
    let process = tr(&format!("ui.regulator.process.{process:?}").to_lowercase());
    match view.and_then(|v| v.effect) {
        Some((ripple, effect)) => tr_args(
            "ui.regulator.title",
            &[
                ("process", &process),
                ("ripple", &ripple.to_string()),
                (
                    "effect",
                    &tr(&format!("ui.regulator.effect.{effect:?}").to_lowercase()),
                ),
            ],
        ),
        None => tr_args("ui.regulator.untuned", &[("process", &process)]),
    }
}

impl VoxelUi {
    /// `config` 是服务端给的设置行和回显行。
    pub(in crate::voxel_ui) fn show_regulator(&mut self, pos: BlockPos, config: &[String]) {
        let knobs = config.iter().find_map(|l| parse_regulate(l));
        let view = config.iter().find_map(|l| RegulationView::parse(l));
        let fields = KNOBS
            .iter()
            .zip(knobs.unwrap_or(MIDDLE))
            .map(|(label, v)| number(label, v.into(), 0, REGULATE_MAX.into()))
            .collect();
        self.show_form(title(view), fields, false, FormTarget::Regulator(pos));
    }
}
