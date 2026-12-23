//! 核电站辅助模块核对：冷却塔、循环水泵房、开关站三份一键图纸已登记到反应堆终端。

use crate::nuclear::count_line;
use mw_play::HALL_PRINTS;

/// 三份核电站辅助图纸的稳定键。
pub(crate) const AUX_PRINTS: [&str; 3] = ["cooling_tower", "pump_house", "switchyard"];

/// 检查三份辅助图纸都已挂在 `plant_terminal_reactor` 下并能导出完整格子清单。
pub(crate) fn check_prints() -> String {
    let good = AUX_PRINTS
        .iter()
        .filter(|id| {
            HALL_PRINTS.iter().any(|p| {
                p.id == **id
                    && p.terminal_block == "plant_terminal_reactor"
                    && !p.layout().is_empty()
            })
        })
        .count();
    count_line("已登记的核电站辅助图纸", good, AUX_PRINTS.len())
}
