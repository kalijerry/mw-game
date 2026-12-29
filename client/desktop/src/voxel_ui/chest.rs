//! 箱子窗口：直接把底座的 `mw_play::Chest` 适配为 `mw_ui::machine::MachineModel`，
//! 不依赖 `mw-machine-ui` 或工厂玩法包。

mod crafter;
pub(super) use crafter::Clip as CrafterClip;
#[cfg(test)]
mod crafter_lookup_tests;
mod remote;

use super::{title, VoxelUi};
use mw_items::{Inventory, ItemId, ItemStack};
use mw_play::{Chest, FrameOutput, VoxelGame, CRAFTER_SLOTS};
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec, Tone};
use mw_ui::machine_recipe::RecipePick;
use mw_ui::UiAction;
use mw_world::BlockPos;

const CHEST_COLS: usize = 9;

/// 只有合成器是这个格数：左边 3×3 合成格，中间是配方按钮，右边一格出成品。
fn crafter_layout(title: &str) -> MachineSpec {
    let mut slots: Vec<SlotSpec> = (0..CRAFTER_SLOTS - 1)
        .map(|i| SlotSpec {
            x: (i % 3) as f32 * 39.0,
            y: (i / 3) as f32 * 39.0,
            role: SlotRole::Input,
        })
        .collect();
    slots.push(SlotSpec {
        x: 6.0 * 39.0,
        y: 39.0,
        role: SlotRole::Output,
    });
    MachineSpec {
        title: title.to_string(),
        height: 3.0 * 39.0,
        slots,
        gauges: Vec::new(),
    }
}

/// 发射器与投掷器固定 3×3 九格窗口。
fn emitter_layout(title: &str) -> MachineSpec {
    let slots = (0..9)
        .map(|i| SlotSpec {
            x: (i % 3) as f32 * 39.0 + 3.0 * 39.0,
            y: (i / 3) as f32 * 39.0,
            role: SlotRole::Input,
        })
        .collect();
    MachineSpec {
        title: title.to_string(),
        height: 3.0 * 39.0,
        slots,
        gauges: Vec::new(),
    }
}

fn layout(title: &str, slots: usize, emitter: bool) -> MachineSpec {
    if slots == CRAFTER_SLOTS {
        return crafter_layout(title);
    }
    if emitter && slots == 9 {
        return emitter_layout(title);
    }
    let rows = slots.div_ceil(CHEST_COLS);
    MachineSpec {
        title: title.to_string(),
        height: rows as f32 * 39.0,
        slots: (0..slots)
            .map(|i| SlotSpec {
                x: (i % CHEST_COLS) as f32 * 39.0,
                y: (i / CHEST_COLS) as f32 * 39.0,
                role: SlotRole::Input,
            })
            .collect(),
        gauges: Vec::new(),
    }
}

struct ChestAdapter<'a> {
    chest: &'a mut Chest,
    spec: MachineSpec,
    slots: Inventory,
    /// 合成器才有。
    crafter: Option<crafter::Panel>,
}

impl<'a> ChestAdapter<'a> {
    fn new(chest: &'a mut Chest, title: &str, emitter: bool) -> Self {
        let view = chest.window_slots();
        let n = view.len();
        let mut slots = Inventory::new(n);
        for (i, s) in view.into_iter().enumerate() {
            slots.set(i, s);
        }
        Self {
            chest,
            spec: layout(title, n, emitter),
            slots,
            crafter: None,
        }
    }

    fn finish(self) -> Vec<ItemStack> {
        let view: Vec<_> = (0..self.slots.len()).map(|i| self.slots.get(i)).collect();
        self.chest.set_window_slots(&view)
    }
}

impl MachineModel for ChestAdapter<'_> {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }

    fn inv(&self) -> &Inventory {
        &self.slots
    }

    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.slots
    }

    fn gauge(&self, _index: usize) -> (u64, u64) {
        (0, 1)
    }

    fn status(&self) -> Option<String> {
        Some(self.crafter.as_ref()?.status(&self.slots).0)
    }

    fn tone(&self) -> Tone {
        let crafter = self.crafter.as_ref();
        crafter.map_or(Tone::Quiet, |c| c.status(&self.slots).1)
    }

    fn ghost(&self, slot: usize) -> Option<ItemId> {
        self.crafter.as_ref()?.ghost(slot)
    }

    fn quick_accepts(&self, slot: usize, item: ItemId) -> bool {
        let takes = self.crafter.as_ref().is_none_or(|c| c.takes(slot, item));
        takes && self.accepts(slot, item)
    }

    fn recipes(&self) -> Option<RecipePick> {
        Some(self.crafter.as_ref()?.pick())
    }

    fn choose_recipe(&mut self, choice: Option<u32>) {
        if let Some(c) = &mut self.crafter {
            c.choose(choice);
        }
    }

    fn buttons(&self) -> Vec<String> {
        self.crafter.as_ref().map_or_else(Vec::new, |c| c.buttons())
    }

    fn press(&mut self, index: usize) {
        if let Some(c) = &mut self.crafter {
            c.press(index);
        }
    }

    /// 换算抽屉的第二格只收对应的储块。
    fn accepts(&self, slot: usize, item: ItemId) -> bool {
        !self.chest.converting() || slot != 1 || self.chest.accepts_large(item)
    }

    fn sortable(&self) -> bool {
        // 合成格的摆法就是配方，整理会打乱。
        !self.chest.converting() && self.slots.len() != CRAFTER_SLOTS
    }
}

impl VoxelUi {
    /// 本帧右键了箱子就开箱子窗口，右键了工作台就开三乘三合成窗口。
    pub(super) fn open_chest_or_bench(&mut self, game: &mut VoxelGame, out: &mut FrameOutput) {
        if let Some(pos) = out.chest.take() {
            if self.local.online {
                self.local.chest_request = Some(pos);
            } else {
                self.open_chest(game, pos);
            }
        }
        if out.bench {
            self.ui.ui.open_inventory(true);
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 合成器的配方部分；别的箱子没有。配方列表第一次用到时建，之后共用。
    fn crafter_panel(&mut self, game: &VoxelGame, chest: &Chest) -> Option<crafter::Panel> {
        if chest.window_slots().len() != CRAFTER_SLOTS {
            return None;
        }
        let options = self
            .crafter_options
            .get_or_insert_with(|| crafter::options(game).into());
        let memory = chest.memory().cloned();
        let options = options.clone();
        Some(crafter::Panel::new(
            game,
            memory,
            options,
            self.crafter_clip,
        ))
    }

    pub(super) fn open_chest(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        if game.is_disposal(pos) {
            self.show_disposal(pos, game.disposal_summary(pos), game.is_sink(pos));
            return;
        }
        let Some(shared) = game.chest_at(pos) else {
            return;
        };
        let name = title(game, pos);
        let capacity = self.ui.player().inv.len();
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        let panel = self.crafter_panel(game, &chest);
        let mut adapter = ChestAdapter::new(&mut chest, &name, game.is_emitter_at(pos));
        adapter.crafter = panel;
        self.ui.ui.open_machine(&adapter, capacity);
        self.chest = Some(pos);
        if !self.local.online {
            self.lock.open(pos, false, None);
        }
        self.ui.notify(UiAction::Opened);
    }

    /// 箱子窗口开着时画这一帧；没开着返回 `None`，由调用方走别的路径。
    pub(super) fn run_chest(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let pos = self.chest.filter(|_| self.ui.machine_open())?;
        let name = title(game, pos);
        let Some(shared) = game.chest_at(pos) else {
            // 窗口开着时箱子被拆了。
            self.chest = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return None;
        };
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        let panel = self.crafter_panel(game, &chest);
        let emitter = game.is_emitter_at(pos);
        let ui = &mut self.ui;
        let mut adapter = ChestAdapter::new(&mut chest, &name, emitter);
        adapter.crafter = panel;
        let full = ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run_with(c, Some(&mut adapter));
            self.lock.draw(c, game, ui, self.local.online, false);
            extra(c);
        });
        if let Some(panel) = adapter.crafter.as_mut() {
            self.crafter_clip = panel.clip;
            if let Some(op) = panel.cmd.take() {
                self.lock.queue(pos, op);
            }
        }
        let refund = adapter.finish();
        ui.with_survival(|s| s.give_all(refund));
        Some(full)
    }
}

#[test]
fn chest_window_keeps_data_on_transfer_and_refunds_the_exact_excess() {
    let (items, _) = mw_play::default_items().unwrap();
    let items = std::sync::Arc::new(items);
    let pick = ItemStack::new(items.id("wooden_pick").unwrap(), 1);
    let a = items.with_entry(pick, "tool.wear", Some(7u32.to_le_bytes().to_vec()));
    let b = items.with_entry(pick, "tool.wear", Some(8u32.to_le_bytes().to_vec()));
    let mut chest = Chest::new(2, items);
    assert_eq!(chest.give(a), 1);
    let mut adapter = ChestAdapter::new(&mut chest, "test", false);
    assert_eq!(adapter.inv().get(0), Some(a));
    adapter.inv_mut().set(1, Some(b.with_count(2)));
    assert_eq!(adapter.finish(), vec![b]);
    assert_eq!(chest.slots(), &[Some(a), Some(b)]);
    let mut adapter = ChestAdapter::new(&mut chest, "test", false);
    assert_eq!(adapter.inv_mut().take_from(0, 1), Some(a));
    assert!(adapter.finish().is_empty());
    assert_eq!(chest.slots(), &[None, Some(b)]);
}
