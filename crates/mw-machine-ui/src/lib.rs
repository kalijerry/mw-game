//! 机器界面与机器库之间的适配。
//!
//! 机器按物品计数存料，界面按格子显示。`MachineAdapter` 在打开界面时把库存摆成格子，
//! 界面操作结束后 `finish` 把差额写回机器。机器库的物品编号与物品注册表的 `ItemId`
//! 数值一致，两边都来自同一份注册表。
#![warn(missing_docs)]

pub mod byproduct_atlas;
mod byproduct_examples;
pub mod chest;
mod layout;
pub mod multiblock_codec;
mod multiblock_codec_io;
pub mod multiblock_expand;
pub mod overclock_hint;
mod readout;
mod recipes;
mod tanks;

pub use layout::{fill, hide_power, layout, sized_layout, totals, TankCell, IN_SLOTS, OUT_SLOTS};
pub use recipes::{input_ghost, recipe_allows, recipe_pick, RecipeFluids, RecipeRow};

use std::cmp::Ordering;
use std::collections::BTreeMap;

use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack};
use mw_machine::{FaceMode, Machine, MachineView, Status};
use mw_ui::machine::{FaceIo, MachineModel, MachineSpec, Tone};
use mw_ui::machine_recipe::RecipePick;
use mw_ui::machine_valve::ValveSetting;

/// 把机器的通行设置转换成窗口按东、西、上、下、南、北绘制的状态。
pub fn face_io(faces: u16) -> [FaceIo; 6] {
    std::array::from_fn(|face| match FaceMode::of(faces, face) {
        FaceMode::Both => FaceIo::Both,
        FaceMode::In => FaceIo::In,
        FaceMode::Out => FaceIo::Out,
        FaceMode::Closed => FaceIo::Closed,
    })
}

/// 一次界面会话内借用机器。`finish` 之前不要推进机器。
pub struct MachineAdapter<'a> {
    machine: &'a mut Machine,
    spec: MachineSpec,
    slots: Inventory,
    /// 摆进格子的数量。机器里放不下格子的部分不在其中，也就不会被误取走。
    shown_in: BTreeMap<u32, u32>,
    shown_out: BTreeMap<u32, u32>,
    /// 配方按钮的选项与本次窗口里点出的选择。
    pick: Option<RecipePick>,
    chosen: Option<Option<u32>>,
    /// 进汽阀按钮的设定与本次窗口里点出的进汽量。
    valve: Option<ValveSetting>,
    valve_set: Option<u64>,
    /// 宿主给出的状态行。
    note: Option<String>,
    /// 是否有配套厂房可补盖。
    hall: bool,
    /// 流体槽读数快照（与 `spec.gauges[2..]` 一一对应）。
    fluid_snaps: Vec<tanks::FluidTankSnap>,
}

impl<'a> MachineAdapter<'a> {
    /// 打开一台机器的窗口会话，把输入、输出库存与流体槽快照摆成窗口布局。
    pub fn new(machine: &'a mut Machine, reg: &ItemRegistry, title: &str) -> Self {
        let mut slots = Inventory::new(IN_SLOTS + OUT_SLOTS);
        let shown_in = fill(reg, &mut slots, 0..IN_SLOTS, machine.input.items());
        let shown_out = fill(
            reg,
            &mut slots,
            IN_SLOTS..IN_SLOTS + OUT_SLOTS,
            machine.output.items(),
        );
        let mut spec = layout(title);
        let fluid_snaps = tanks::collect_fluid_gauges(machine, &mut spec.gauges);
        Self {
            machine,
            spec,
            slots,
            shown_in,
            shown_out,
            pick: None,
            chosen: None,
            valve: None,
            valve_set: None,
            note: None,
            hall: false,
            fluid_snaps,
        }
    }

    /// 给窗口加上配方按钮。
    pub fn with_recipes(mut self, pick: Option<RecipePick>) -> Self {
        self.pick = pick;
        self
    }

    /// 用宿主给出的状态行（带缺哪种料、差多少）代替默认的简短状态。
    pub fn with_status(mut self, status: Option<String>) -> Self {
        self.note = status;
        self
    }

    /// 给窗口加上进汽阀按钮（大型汽轮机的控制器）。
    pub fn with_valve(mut self, valve: Option<ValveSetting>) -> Self {
        self.valve = valve;
        self
    }

    /// 标题栏右侧是否显示“补盖厂房”按钮。
    pub fn with_hall(mut self, hall: bool) -> Self {
        self.hall = hall;
        self
    }

    /// 玩家在窗口里点出的进汽量（毫升/秒）；没点过为 `None`。
    pub fn valve_set(&self) -> Option<u64> {
        self.valve_set
    }

    /// 玩家在窗口里点出的配方选择：没点过为 `None`，点到自动为 `Some(None)`。
    pub fn chosen(&self) -> Option<Option<u32>> {
        self.chosen
    }

    /// 把界面里的变化写回机器，返回机器放不下、应退还给玩家的物品。
    pub fn finish(self) -> Vec<ItemStack> {
        let mut refund = Vec::new();
        let now = totals(&self.slots, 0..IN_SLOTS);
        for id in now
            .keys()
            .chain(self.shown_in.keys())
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            let (a, b) = (
                now.get(&id).copied().unwrap_or(0),
                self.shown_in.get(&id).copied().unwrap_or(0),
            );
            match a.cmp(&b) {
                Ordering::Greater => {
                    let taken = self.machine.input.insert(id, a - b);
                    if taken < a - b {
                        refund.push(ItemStack::new(ItemId(id), a - b - taken));
                    }
                }
                Ordering::Less => {
                    self.machine.input.extract(id, b - a);
                }
                Ordering::Equal => {}
            }
        }
        let now = totals(&self.slots, IN_SLOTS..IN_SLOTS + OUT_SLOTS);
        for (&id, &before) in &self.shown_out {
            let after = now.get(&id).copied().unwrap_or(0);
            self.machine
                .output
                .extract(id, before.saturating_sub(after));
        }
        refund
    }
}

impl MachineModel for MachineAdapter<'_> {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }

    fn inv(&self) -> &Inventory {
        &self.slots
    }

    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.slots
    }

    fn gauge(&self, index: usize) -> (u64, u64) {
        let batches = self.machine.batches();
        match index {
            0 => batches
                .first()
                .map_or((0, 1), |b| (b.progress_ms, b.duration_ms.max(1))),
            // 供电：有批次在跑时看电网给了多少。电网按需供电，没有存量，
            // 所以满格表示需求全部满足，空格表示批次在等电。
            1 => {
                let demand: u64 = batches.iter().map(|b| b.power).sum();
                match self.machine.status() {
                    Status::Running => (demand, demand.max(1)),
                    _ => (0, demand.max(1)),
                }
            }
            _ => self
                .fluid_snaps
                .get(index.saturating_sub(2))
                .map_or((0, 1), |s| (s.amount, s.capacity)),
        }
    }

    fn active_batches(&self) -> usize {
        self.machine.batches().len()
    }

    fn status(&self) -> Option<String> {
        self.note
            .clone()
            .or_else(|| Some(readout::status_text(self.machine.status())))
    }

    fn tone(&self) -> Tone {
        readout::tone(self.machine.status())
    }

    fn face_io(&self) -> Option<[FaceIo; 6]> {
        Some(face_io(self.machine.faces()))
    }

    fn readout(&self) -> Option<String> {
        let batches = self.machine.batches();
        Some(readout::line(batches.first(), self.pick.as_ref()))
    }

    fn accepts(&self, slot: usize, item: ItemId) -> bool {
        slot < IN_SLOTS && self.machine.input.space(item.0) > 0
    }

    fn quick_accepts(&self, slot: usize, item: ItemId) -> bool {
        if !self.accepts(slot, item) {
            return false;
        }
        recipe_allows(self.recipes().as_ref(), item)
            .unwrap_or_else(|| self.machine.accepts_input(item.0))
    }

    fn ghost(&self, slot: usize) -> Option<ItemId> {
        input_ghost(&self.slots, IN_SLOTS, self.recipes().as_ref(), slot)
    }

    fn recipes(&self) -> Option<RecipePick> {
        let mut pick = self.pick.clone()?;
        if let Some(c) = self.chosen {
            pick.current = c;
        }
        Some(pick)
    }

    fn choose_recipe(&mut self, choice: Option<u32>) {
        self.chosen = Some(choice);
    }

    fn valve(&self) -> Option<ValveSetting> {
        let mut valve = self.valve?;
        if let Some(v) = self.valve_set {
            valve.now = v;
        }
        Some(valve)
    }

    fn set_valve(&mut self, ml_s: u64) {
        self.valve_set = Some(ml_s);
    }

    fn can_cover_hall(&self) -> bool {
        self.hall
    }
}
