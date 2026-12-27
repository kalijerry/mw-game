//! 燃料电池（暂定布局）：宽 3、高 2、深 3 的电堆间，控制器在前排下层中间，其余表面是三档起的通用外壳。
//!
//! 中间一排下层是三个电解质单元位（一代、二代都放得下，见 [`super::PlantPart`]），装一个就能运转。
//! 口位置（壳格兼作口位，不放口方块就仍是外壳）：
//! - 后面下层中间 `(0,0,2)`：能量口；
//! - 后面下层两侧 `(-1,0,2)`、`(1,0,2)`：流体入口，一个进氢、一个进氧；
//! - 后面上层中间 `(0,1,2)`：流体出口，出水。

use super::plan::{surface, tiers, Plan};
use super::{PlantPart, ENERGY_PORT_PREFIX, FLUID_IN_PREFIX, FLUID_OUT_PREFIX, SHELL_PREFIX};

/// 蓝图编号。
pub const FUEL_CELL_ID: &str = "base:fuel_cell";
const CONTROLLER: &str = "base:fuel_cell_controller_t3";
/// 电解质单元的两代方块。
const STACKS: [PlantPart; 2] = [PlantPart::CellStack, PlantPart::CellStackHigh];

/// 外壳从三档起，和电解质单元的最低要求一致。
fn shells() -> Vec<String> {
    tiers(SHELL_PREFIX).split_off(2)
}

pub(super) fn block_names() -> Vec<String> {
    let mut out = vec![CONTROLLER.to_owned()];
    out.extend(shells());
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out.extend(tiers(FLUID_IN_PREFIX));
    out.extend(tiers(FLUID_OUT_PREFIX));
    out.extend(STACKS.map(|p| p.block().to_owned()));
    out
}

/// 燃料电池蓝图 JSON。
pub fn fuel_cell_blueprint_json() -> String {
    let shell = shells();
    let mut plan = Plan::new(FUEL_CELL_ID, &[CONTROLLER.to_owned()]);
    plan.port(
        [0, 0, 2],
        &tiers(ENERGY_PORT_PREFIX),
        &shell,
        "power",
        false,
    );
    for x in [-1, 1] {
        plan.port(
            [x, 0, 2],
            &tiers(FLUID_IN_PREFIX),
            &shell,
            "fluid_in",
            false,
        );
    }
    plan.port(
        [0, 1, 2],
        &tiers(FLUID_OUT_PREFIX),
        &shell,
        "fluid_out",
        false,
    );
    let stacks = STACKS.map(|p| p.block().to_owned());
    for &at in PlantPart::CellStack.slots() {
        plan.port(at, &stacks, &shell, "supply", true);
    }
    for at in surface([-1, 0, 0], [1, 1, 2]) {
        if at != [0, 0, 0] && !plan.taken(at) {
            plan.wall(at, &shell);
        }
    }
    plan.json()
}
