//! 这台机器的窗口要摆几个物品格、几个液槽。

use mw_items::ItemRegistry;
use mw_machine_ui::{TankCell, IN_SLOTS, OUT_SLOTS};
use mw_play::MachineWindow;
use mw_ui::draw::Color;
use mw_ui::i18n::tr;

/// 一侧最多摆这么多格。
const MOST: usize = 9;

/// 输入格与输出格数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Cells {
    pub inputs: usize,
    pub outputs: usize,
}

impl Cells {
    /// 配方里用料和产物最多的种数，再保证现有存货都摆得下。
    /// 没有配方也没有液槽的设备说不准收什么，照旧摆四格对四格。
    pub(in super::super) fn of(items: &ItemRegistry, win: &MachineWindow) -> Self {
        if win.recipes.is_empty() && win.tanks.is_empty() {
            return Self {
                inputs: IN_SLOTS,
                outputs: OUT_SLOTS,
            };
        }
        let side = |held: &[(String, u32)], input: bool| {
            let stacks: usize = held
                .iter()
                .filter_map(|(key, n)| Some(n.div_ceil(items.max_stack(items.id(key)?))))
                .map(|n| n as usize)
                .sum();
            let most = win.recipes.iter().map(|r| {
                let list = if input { &r.inputs } else { &r.outputs };
                let has = |k: &str| held.iter().any(|h| h.0 == k);
                // 和现有存货配得上的配方，还缺几种料就另留几格；配不上的只按它自己的种数算。
                if input && list.iter().any(|(k, _)| has(k)) {
                    list.len()
                        .max(stacks + list.iter().filter(|(k, _)| !has(k)).count())
                } else {
                    list.len()
                }
            });
            most.max().unwrap_or(0).max(stacks).min(MOST)
        };
        Self {
            inputs: side(&win.inputs, true),
            outputs: side(&win.outputs, false),
        }
    }

    /// 两边各取较大者。
    pub(in super::super) fn grown(self, other: Self) -> Self {
        Self {
            inputs: self.inputs.max(other.inputs),
            outputs: self.outputs.max(other.outputs),
        }
    }
}

/// 液槽的颜色和槽下的名字，顺序同服务端给的（输入在前）。
pub(super) fn tank_cells(win: &MachineWindow) -> Vec<TankCell> {
    let cell = |t: &mw_play::SideTank| {
        let (color, name) = if t.fluid.is_empty() {
            (Color(0, 0, 0, 255), tr("ui.machine.tank_empty"))
        } else {
            let key = format!("play.fluid.{}", t.fluid);
            let name = tr(&key);
            let name = if name == key { t.fluid.clone() } else { name };
            (super::super::super::tank::fluid_color(&t.fluid), name)
        };
        TankCell {
            output: t.output,
            color,
            name,
        }
    };
    win.tanks.iter().map(cell).collect()
}

/// 各液槽的现量与容量。
pub(super) fn levels(win: &MachineWindow) -> Vec<(u64, u64)> {
    let level = |t: &mw_play::SideTank| (u64::from(t.amount), u64::from(t.capacity.max(1)));
    win.tanks.iter().map(level).collect()
}
