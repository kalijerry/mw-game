//! 这台机器的窗口要摆几个物品格、几个液槽。

use mw_items::ItemRegistry;
use mw_machine_ui::{TankCell, IN_SLOTS, OUT_SLOTS};
use mw_play::MachineWindow;
use mw_ui::draw::Color;
use mw_ui::i18n::tr;

/// 一侧最多摆这么多格。
const MOST: usize = 9;
/// 进出料口这类没有配方的设备只有一侧有货时，整宽摆开的上限。
const MOST_HELD: usize = 27;

/// 输入格与输出格数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Cells {
    pub inputs: usize,
    pub outputs: usize,
}

impl Cells {
    /// 配方里用料和产物最多的种数，再保证现有存货都摆得下。
    /// 没有配方也没有液槽的设备说不准收什么，至少四格对四格，存货更多就按存货加格。
    pub(in super::super) fn of(items: &ItemRegistry, win: &MachineWindow) -> Self {
        let count = |held: &[(String, u32)]| -> usize {
            held.iter()
                .filter_map(|(key, n)| Some(n.div_ceil(items.max_stack(items.id(key)?))))
                .map(|n| n as usize)
                .sum()
        };
        if win.recipes.is_empty() && win.tanks.is_empty() {
            return Self::held(count(&win.inputs), count(&win.outputs));
        }
        let side = |held: &[(String, u32)], input: bool| {
            let stacks = count(held);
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

    /// 只按存货摆。一侧超过九格而另一侧空着时，空的一侧让出位置整宽摆开。
    fn held(inputs: usize, outputs: usize) -> Self {
        let side = |have: usize, other: usize, base: usize| match (have, other) {
            (0, o) if o > MOST => 0,
            (h, 0) => h.clamp(base, MOST_HELD),
            (h, _) => h.clamp(base, MOST),
        };
        Self {
            inputs: side(inputs, outputs, IN_SLOTS),
            outputs: side(outputs, inputs, OUT_SLOTS),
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

/// 空的进料槽写要灌什么：选中的配方（没选就是全部配方）在这个位置只要一种流体时写它的名字。
pub(super) fn name_wanted(cells: &mut [TankCell], win: &MachineWindow) {
    let chosen = |r: &&mw_play::RecipeRow| win.choice.is_none_or(|id| r.id == id);
    let inputs = cells.iter_mut().zip(&win.tanks).filter(|(c, _)| !c.output);
    for (at, (cell, tank)) in inputs.enumerate() {
        let mut wanted = win
            .recipes
            .iter()
            .filter(chosen)
            .filter_map(|r| r.fluid_inputs.get(at).map(|f| f.0.as_str()));
        let first = wanted.next();
        if let Some(key) = first.filter(|&k| tank.fluid.is_empty() && wanted.all(|w| w == k)) {
            let lang = format!("play.fluid.{key}");
            let name = tr(&lang);
            cell.name = if name == lang { key.to_owned() } else { name };
        }
    }
}

/// 各液槽的现量与容量。
pub(super) fn levels(win: &MachineWindow) -> Vec<(u64, u64)> {
    let level = |t: &mw_play::SideTank| (u64::from(t.amount), u64::from(t.capacity.max(1)));
    win.tanks.iter().map(level).collect()
}
