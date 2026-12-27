//! 状态性质和一行读数。

use mw_machine::{BatchView, Block, Status};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::machine::Tone;
use mw_ui::machine_recipe::RecipePick;

/// 窗口标题栏的状态文字：运转、等电或停摆的原因。
pub(crate) fn status_text(status: Status) -> String {
    match status {
        Status::Running => "运转中".into(),
        Status::Paused(_) => "等电：电网供不上".into(),
        Status::Idle(Block::NoOrder) => "待机：没有可做的配方".into(),
        Status::Idle(Block::TierTooLow) => "停摆：机器档位不够".into(),
        Status::Idle(Block::MissingInput(_)) => "待机：缺料".into(),
        Status::Idle(Block::OutputFull(_)) => "停摆：输出格已满，请取走产物".into(),
        Status::Idle(Block::SlotsBusy) => "忙碌：工位已占满".into(),
        Status::Idle(Block::MissingFluid(_)) => "待机：缺流体".into(),
        Status::Idle(Block::FluidFull(_)) => "停摆：流体槽已满".into(),
        Status::Idle(Block::Unserved) => "停机：旁边缺配套的柜子".into(),
        Status::Idle(Block::Crowded) => "停机：离别的机器太近".into(),
        Status::Idle(Block::Unsteady) => "停机：冷热条件不对".into(),
        Status::Idle(Block::Switched) => "停机：开关件信号不够".into(),
    }
}

pub(crate) fn tone(status: Status) -> Tone {
    match status {
        Status::Running => Tone::Running,
        Status::Idle(Block::NoOrder | Block::MissingInput(_) | Block::MissingFluid(_)) => {
            Tone::Waiting
        }
        Status::Idle(Block::SlotsBusy) => Tone::Running,
        Status::Idle(Block::Switched) => Tone::Quiet,
        Status::Paused(_)
        | Status::Idle(
            Block::TierTooLow
            | Block::OutputFull(_)
            | Block::FluidFull(_)
            | Block::Unserved
            | Block::Crowded
            | Block::Unsteady,
        ) => Tone::Blocked,
    }
}

/// 最靠前批次的用时、按它折算的每分钟件数和功率。配方表里查不到这条时只报用时。
pub(crate) fn line(batch: Option<&BatchView>, pick: Option<&RecipePick>) -> String {
    let Some(b) = batch.filter(|b| b.duration_ms > 0) else {
        return tr("ui.machine.readout_idle");
    };
    let secs = format!("{:.1}", b.duration_ms as f64 / 1000.0);
    let recipe = pick.and_then(|p| p.options.iter().find(|o| o.id == b.recipe_id));
    let Some(recipe) = recipe else {
        return tr_args("ui.machine.readout_time", &[("secs", &secs)]);
    };
    let made: u64 = recipe.outputs.iter().map(|&(_, n)| u64::from(n)).sum();
    let rate = made as f64 * 60_000.0 / b.duration_ms as f64;
    tr_args(
        "ui.machine.readout",
        &[
            ("secs", &secs),
            ("rate", &format!("{rate:.0}")),
            ("power", &b.power.to_string()),
        ],
    )
}
