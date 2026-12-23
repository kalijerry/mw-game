//! 核电站辅助模块图纸：冷却塔、循环水泵房、开关站。
//!
//! 几何数据统一来自 `mw_structure::power_plants::nuclear_aux`（经 `mw_mod_structure` 转发），
//! 本文件只把三份模块登记为 `plant_terminal_reactor` 下可一键铺设的 [`HallPrint`]，
//! 单机与联机共用同一份逐格清单，缺料时按工程仓流程停下等料。

use super::{HallPrint, PrintCell};
use mw_mod_structure::{
    aux_hall_cells, COOLING_TOWER_HALL_ID, PUMP_HOUSE_HALL_ID, SWITCHYARD_HALL_ID,
};
use std::collections::BTreeMap;

const REACTOR: &str = "plant_terminal_reactor";

const fn module(id: &'static str, terminal: PrintCell, last: PrintCell) -> HallPrint {
    HallPrint {
        id,
        terminal_block: REACTOR,
        terminal,
        last,
        shell: |_| "concrete",
        rooms: None,
        fixtures: &[],
    }
}

/// 双曲线冷却塔（21×25×21）：收腰汽口接入汽轮机白汽反馈，前后预留冷热水口。
pub(super) const COOLING_TOWER: HallPrint = module("cooling_tower", [1, 1, 1], [20, 24, 20]);
/// 循环水泵房（21×9×13）：三台卧式循环泵、进出水总管与外部接口。
pub(super) const PUMP_HOUSE: HallPrint = module("pump_house", [2, 1, 1], [20, 8, 12]);
/// 开关站（25×12×17）：两套升压变压器间隔、绝缘子与连通的五档架空母线。
pub(super) const SWITCHYARD: HallPrint = module("switchyard", [1, 1, 1], [24, 11, 16]);

/// 核电站辅助模块的布局；不是这三张图纸时返回 `None`。
pub(super) fn layout_of(id: &str) -> Option<BTreeMap<PrintCell, &'static str>> {
    let (module_id, terminal) = match id {
        "cooling_tower" => (COOLING_TOWER_HALL_ID, COOLING_TOWER.terminal),
        "pump_house" => (PUMP_HOUSE_HALL_ID, PUMP_HOUSE.terminal),
        "switchyard" => (SWITCHYARD_HALL_ID, SWITCHYARD.terminal),
        _ => return None,
    };
    let cells = aux_hall_cells(module_id)?;
    let mut out = BTreeMap::new();
    for (at, block) in cells {
        if at == terminal {
            continue;
        }
        let Some(full) = block else { continue };
        let name = full.strip_prefix("base:").unwrap_or(full);
        out.insert(at, name);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_structure::aux_hall_bounds;

    #[test]
    fn aux_prints_match_structure_bounds() {
        for (print, id) in [
            (&COOLING_TOWER, COOLING_TOWER_HALL_ID),
            (&PUMP_HOUSE, PUMP_HOUSE_HALL_ID),
            (&SWITCHYARD, SWITCHYARD_HALL_ID),
        ] {
            let (terminal, last) = aux_hall_bounds(id).unwrap();
            assert_eq!(print.terminal, terminal, "{}", print.id);
            assert_eq!(print.last, last, "{}", print.id);
        }
    }
}
