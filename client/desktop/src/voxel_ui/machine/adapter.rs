//! 联机机器窗口的适配：把服务端的 [`MachineWindow`] 摆成格子，并算出画完后的差额。

mod look;
mod size;

use super::generator::layout as generator_layout;
use look::{name_power, readout, readout_layout, tone};
use mw_items::{Inventory, ItemId, ItemRegistry};
use mw_machine_ui::{
    fill, input_ghost, recipe_allows, recipe_pick, sized_layout, totals, IN_SLOTS, OUT_SLOTS,
};
use mw_play::window_text::{meter_lines, outage_lines, process_lines, pumped_lines, status_text};
use mw_play::{MachineWindow, WindowState};
use mw_ui::i18n::{item_def_name, tr_args};
use mw_ui::machine::{MachineModel, MachineSpec, Tone};
use mw_ui::machine_recipe::RecipePick;
use mw_ui::machine_valve::ValveSetting;
pub(super) use size::Cells;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
mod deltas;

/// 一帧的差额，各为 (物品编号, 件数)。
#[derive(Default)]
pub(super) struct Deltas {
    /// 放入或加燃料。
    pub put: Vec<(u32, u32)>,
    /// 从输出口取走。
    pub took: Vec<(u32, u32)>,
    /// 从输入口取回。
    pub withdrawn: Vec<(u32, u32)>,
}

/// 窗口形态：普通机器、烧燃料的发电机、没有油箱的免费电源。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Machine,
    Fuel,
    Free,
}

pub(super) fn shape(win: &MachineWindow) -> Shape {
    // 计量表、断电记录仪和蓄能站没有格子，和免费电源一样只有读数。
    if readout_only(win) {
        return Shape::Free;
    }
    match &win.generator {
        None => Shape::Machine,
        Some(g) if g.free => Shape::Free,
        Some(_) => Shape::Fuel,
    }
}

fn readout_only(win: &MachineWindow) -> bool {
    win.meter.is_some() || win.outages.is_some() || win.pumped.is_some()
}

pub(super) struct Adapter {
    spec: MachineSpec,
    pub(super) slots: Inventory,
    pub(super) shape: Shape,
    /// 摆了几个输入格和输出格。
    pub(super) cells: Cells,
    fuels: Vec<ItemId>,
    /// 这台机器各条配方要的物品；空表示它不按配方收料。
    ingredients: BTreeSet<u32>,
    status: String,
    tone: Tone,
    /// 只有加工机器有读数行。
    readout: Option<String>,
    /// 普通加工机器窗口快照提供的只读面状态。
    faces: Option<u16>,
    /// 断电记录仪的逐条文字。
    rows: Vec<String>,
    gauges: [(u64, u64); 2],
    /// 各液槽的现量与容量，排在进度和供电之后。
    tank_levels: Vec<(u64, u64)>,
    /// 摆进格子的输入与输出，用来算这一帧的差额。
    shown_in: BTreeMap<u32, u32>,
    shown_out: BTreeMap<u32, u32>,
    /// 配方按钮的选项与本次窗口里点出的选择。
    pick: Option<RecipePick>,
    pub(super) chosen: Option<Option<u32>>,
    /// 进汽阀按钮的设定与本次窗口里点出的进汽量。
    valve: Option<ValveSetting>,
    pub(super) valve_set: Option<u64>,
    /// 分格罐窗的旁侧按钮与点击。
    pub(super) compartment_settings: bool,
    pub(super) edit_compartments: bool,
    /// 是否有配套厂房可补盖。
    hall: bool,
    /// 是否为抽水蓄能站等储能模式。
    is_storage: bool,
}

fn ids(items: &ItemRegistry, stacks: &[(String, u32)]) -> Vec<(u32, u32)> {
    stacks
        .iter()
        .filter_map(|(key, n)| Some((items.id(key)?.0, *n)))
        .collect()
}

impl Adapter {
    pub(super) fn new(items: &ItemRegistry, win: &MachineWindow, name: &str) -> Self {
        Self::with_cells(items, win, name, Cells::of(items, win))
    }

    /// 按指定的格数摆：窗口开着时格位不能变。
    pub(super) fn with_cells(
        items: &ItemRegistry,
        win: &MachineWindow,
        name: &str,
        cells: Cells,
    ) -> Self {
        let shape = shape(win);
        let item_name = |key: &str| {
            items
                .id(key)
                .map_or_else(|| key.to_owned(), |id| item_def_name(items.get(id)))
        };
        // 进度条已经画出进度，状态行只说运转、停摆或闲置的原因。
        let mut status = status_text(win, &item_name);
        // 只有加工机器按用到的格数摆，其余形态照旧。
        let cells = match shape {
            Shape::Machine => cells,
            _ => Cells {
                inputs: IN_SLOTS,
                outputs: OUT_SLOTS,
            },
        };
        let mut slots = Inventory::new(cells.inputs + cells.outputs);
        let mut tank_levels = Vec::new();
        let mut lines = outage_lines(win);
        lines.extend(pumped_lines(win));
        lines.extend(meter_lines(win));
        lines.extend(process_lines(win, &item_name));
        let (spec, shown_in, shown_out, fuels, gauges) = match (shape, &win.generator) {
            _ if readout_only(win) => {
                let (spec, gauges) = readout_layout(name, &lines, win);
                (spec, BTreeMap::new(), BTreeMap::new(), Vec::new(), gauges)
            }
            (Shape::Machine, _) | (_, None) => {
                let (ins, outs) = (cells.inputs, cells.outputs);
                let shown_in = fill(items, &mut slots, 0..ins, ids(items, &win.inputs));
                let range = ins..ins + outs;
                let shown_out = fill(items, &mut slots, range, ids(items, &win.outputs));
                let (cur, total) = win.progress;
                let power = u64::from(win.state == WindowState::Running);
                let gauges = [(cur, total.max(1)), (power, 1)];
                let mut tanks = size::tank_cells(win);
                size::name_wanted(&mut tanks, win);
                tank_levels = size::levels(win);
                let mut spec = sized_layout(name, ins, outs, &tanks);
                name_power(&mut spec, win.feed);
                if !lines.is_empty() {
                    spec.height += lines.len() as f32 * mw_ui::machine::ROW_HEIGHT + 12.0;
                }
                (spec, shown_in, shown_out, Vec::new(), gauges)
            }
            (Shape::Fuel, Some(g)) => {
                let fuels = g
                    .fuel_items
                    .iter()
                    .filter_map(|(k, _)| items.id(k))
                    .collect();
                let gauges = [(g.fuel.0, g.fuel.1.max(1)), (0, 1)];
                (
                    generator_layout(name),
                    BTreeMap::new(),
                    BTreeMap::new(),
                    fuels,
                    gauges,
                )
            }
            (Shape::Free, Some(g)) => {
                let spec = MachineSpec {
                    title: name.to_owned(),
                    height: 24.0,
                    slots: Vec::new(),
                    gauges: Vec::new(),
                };
                let gauges = [(g.output.0, g.output.1.max(1)), (0, 1)];
                (spec, BTreeMap::new(), BTreeMap::new(), Vec::new(), gauges)
            }
        };
        if let Some(g) = &win.generator {
            let (now, max) = (g.output.0.to_string(), g.output.1.to_string());
            status = format!(
                "{status}  {}",
                tr_args("play.factory.gen_output", &[("now", &now), ("max", &max)])
            );
        }
        let rows = win.recipes.iter().filter_map(|r| {
            let ids = |v: &[(String, u32)]| -> Option<Vec<_>> {
                v.iter().map(|(k, n)| Some((items.id(k)?, *n))).collect()
            };
            let fluids = (r.fluid_inputs.clone(), r.fluid_outputs.clone());
            Some((r.id, ids(&r.inputs)?, ids(&r.outputs)?, fluids))
        });
        let mut pick = recipe_pick(items, rows, win.choice).filter(|_| shape == Shape::Machine);
        if let Some(pick) = &mut pick {
            pick.must_pick = win.must_pick;
        }
        let valve = win
            .valve
            .map(|(now, default, max)| ValveSetting { now, default, max })
            .filter(|_| shape == Shape::Machine);
        Self {
            pick,
            chosen: None,
            valve,
            valve_set: None,
            compartment_settings: false,
            edit_compartments: false,
            hall: false,
            is_storage: win.pumped.as_ref().is_some_and(|p| p.formed),
            spec,
            slots,
            shape,
            cells,
            tank_levels,
            fuels,
            ingredients: win
                .recipes
                .iter()
                .flat_map(|r| r.inputs.iter().filter_map(|(key, _)| items.id(key)))
                .map(|id| id.0)
                .collect(),
            status,
            tone: tone(win),
            readout: (shape == Shape::Machine && !readout_only(win))
                .then(|| readout(win.progress.1)),
            faces: (shape == Shape::Machine && win.process.is_none()).then_some(win.faces),
            rows: lines,
            gauges,
            shown_in,
            shown_out,
        }
    }

    /// 标题栏右侧是否显示“补盖厂房”按钮。
    pub(super) fn with_hall(mut self, hall: bool) -> Self {
        self.hall = hall;
        self
    }
}

#[cfg(test)]
mod tests;
