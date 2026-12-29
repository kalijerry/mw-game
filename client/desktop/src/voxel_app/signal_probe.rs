//! F3 信号探测行（独立文件，避免触碰已达 300 行的 `overlay/{mod,hud}.rs`）。

use mw_play::VoxelGame;

/// 若准星正指着信号电路方块，格式化为 F3 面板的实时强度与振动频段行。
pub(super) fn signal_probe_line(game: &VoxelGame, cell: mw_player::CellVec) -> Option<String> {
    let name = game.block_name_at(cell)?;
    let (level, detail) = game.signal_debug_info(&name)?;
    let level_s = level.to_string();
    Some(mw_ui::i18n::tr_args(
        "desk.flow.signal_line",
        &[("level", &level_s), ("detail", &detail)],
    ))
}
