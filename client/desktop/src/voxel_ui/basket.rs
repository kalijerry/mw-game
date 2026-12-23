//! 手提篮窗口：复用 `mw_ui::machine::MachineModel`，内容随手提篮物品的附加数据走。
//! 单机直接经 `mw_play::basket` 写回；联机同时把格子操作翻成 `farm_basket` 意图命令发往服务端。

use super::VoxelUi;
use mw_items::{Inventory, ItemId, ItemStack};
use mw_play::basket::{
    basket_allows, basket_op_text, is_basket_stack, read_basket, write_basket, BasketOp,
    BASKET_SLOTS, BASKET_SYSTEM,
};
use mw_play::{Action, InvOp, RemoteCmd};
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_PLACE, KIND_QUICK};
use mw_ui::slots::Region;
use mw_ui::UiAction;

const BASKET_COLS: usize = 6;

fn layout(title: &str) -> MachineSpec {
    // 9 列窗口里居中摆 6×2，左右对称。
    let offset_x = ((9.0 * 39.0 - 3.0) - (BASKET_COLS as f32 * 39.0 - 3.0)) / 2.0;
    let rows = BASKET_SLOTS.div_ceil(BASKET_COLS);
    MachineSpec {
        title: title.to_string(),
        height: rows as f32 * 39.0,
        slots: (0..BASKET_SLOTS)
            .map(|i| SlotSpec {
                x: (offset_x + (i % BASKET_COLS) as f32 * 39.0).floor(),
                y: (i / BASKET_COLS) as f32 * 39.0,
                role: SlotRole::Input,
            })
            .collect(),
        gauges: Vec::new(),
    }
}

pub(super) struct BasketAdapter {
    allowed: Vec<bool>,
    spec: MachineSpec,
    slots: Inventory,
}

impl BasketAdapter {
    fn new(
        items: &mw_items::ItemRegistry,
        basket: ItemStack,
        title: &str,
    ) -> Result<Self, String> {
        let view = read_basket(items, basket)?;
        let mut slots = Inventory::new(BASKET_SLOTS);
        for (i, s) in view.into_iter().enumerate() {
            slots.set(i, s);
        }
        let allowed = (0..items.len())
            .map(|i| basket_allows(items, ItemId(i as u32)))
            .collect();
        Ok(Self {
            allowed,
            spec: layout(title),
            slots,
        })
    }

    fn finish(self, items: &mw_items::ItemRegistry, basket: ItemStack) -> Result<ItemStack, String> {
        let view: Vec<_> = (0..self.slots.len()).map(|i| self.slots.get(i)).collect();
        write_basket(items, basket, &view)
    }
}

impl MachineModel for BasketAdapter {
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

    fn accepts(&self, _slot: usize, item: ItemId) -> bool {
        self.allowed
            .get(item.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    fn sortable(&self) -> bool {
        false
    }
}

impl VoxelUi {
    /// 当前打开的手提篮所在的快捷栏格号。
    pub fn open_basket_slot(&self) -> Option<usize> {
        self.basket.filter(|_| self.ui.machine_open())
    }

    /// 打开快捷栏第 `slot` 格的手提篮窗口。
    pub(super) fn open_basket(&mut self, slot: usize) {
        let Some(stack) = self.ui.player().inv.get(slot) else {
            return;
        };
        if stack.count != 1 || !is_basket_stack(self.ui.items(), stack) {
            return;
        }
        let title = mw_ui::i18n::item_def_name(self.ui.items().get(stack.item));
        let capacity = self.ui.player().inv.len();
        let adapter = match BasketAdapter::new(self.ui.items(), stack, &title) {
            Ok(a) => a,
            Err(e) => {
                crate::diag::log(
                    mw_telemetry::Level::Warn,
                    "voxel_ui",
                    &format!("手提篮无法打开：{e}"),
                );
                return;
            }
        };
        self.ui.ui.open_machine(&adapter, capacity);
        self.basket = Some(slot);
        self.ui.notify(UiAction::Opened);
    }

    /// 手提篮窗口开着时画这一帧；没开着返回 `None`。
    pub(super) fn run_basket(
        &mut self,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let slot = self.basket.filter(|_| self.ui.machine_open())?;
        let Some(basket_stack) = self
            .ui
            .player()
            .inv
            .get(slot)
            .filter(|&s| s.count == 1 && is_basket_stack(self.ui.items(), s))
        else {
            self.basket = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return None;
        };
        let title = mw_ui::i18n::item_def_name(self.ui.items().get(basket_stack.item));
        let pre = self.ui.player().clone();
        let had_cursor = pre.cursor.0.is_some();
        let ui = &mut self.ui;
        let Ok(mut adapter) = BasketAdapter::new(ui.items(), basket_stack, &title) else {
            self.basket = None;
            ui.ui.close();
            ui.notify(UiAction::Closed);
            return None;
        };
        let full = ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        });
        // 禁止在开窗时把当前正打开的手提篮移走或塞进自己。
        if ui.player().inv.get(slot) != Some(basket_stack) {
            ui.with_survival(|s| *s.inv = pre);
            let _ = ui.take_slot_ops();
            return Some(full);
        }
        commit_basket_or_rollback(ui, adapter, slot, basket_stack, pre);
        if self.local.online && had_cursor && !ui.machine_open() {
            // 联机按 Esc 关窗时界面本地已把光标物品放回背包，同步发 GridClear 让服务端也收回。
            self.local.refill.push(Action::Inv(InvOp {
                kind: 7,
                slot: 0,
                slot2: 0,
                button: 0,
            }));
        }
        Some(full)
    }

    /// 联机时把当前手提篮窗口里的格子操作翻成服务端命令。
    pub(crate) fn translate_basket_ops(
        &self,
        hand: usize,
        ops: &[SlotOp],
        aim: [u16; 2],
    ) -> Vec<RemoteCmd> {
        let mut out = Vec::new();
        for op in ops {
            let touches_hand = op.region == Region::Player
                && match op.kind {
                    KIND_CLICK | KIND_PLACE | KIND_QUICK => usize::from(op.slot) == hand,
                    mw_ui::slot_ops::KIND_SWAP => {
                        usize::from(op.slot) == hand || usize::from(op.slot2) == hand
                    }
                    mw_ui::slot_ops::KIND_DRAG => {
                        (usize::from(op.slot)..=usize::from(op.slot2)).contains(&hand)
                    }
                    _ => false,
                };
            if touches_hand {
                continue;
            }
            let basket_op = match op.region {
                Region::Machine => match op.kind {
                    KIND_CLICK if op.button == 0 => Some(BasketOp::Left(usize::from(op.slot))),
                    KIND_CLICK if op.button == 1 => Some(BasketOp::Right(usize::from(op.slot))),
                    KIND_PLACE if op.count > 0 => Some(BasketOp::Place {
                        slot: usize::from(op.slot),
                        count: op.count,
                    }),
                    KIND_QUICK => Some(BasketOp::Take(usize::from(op.slot))),
                    _ => None,
                },
                Region::Player if op.kind == KIND_QUICK => {
                    Some(BasketOp::Put(usize::from(op.slot)))
                }
                _ => None,
            };
            if let Some(bop) = basket_op {
                let (verb, arg) = basket_op_text(hand, bop);
                out.push(RemoteCmd::Intent {
                    system: BASKET_SYSTEM.to_owned(),
                    verb: verb.to_owned(),
                    arg,
                });
                continue;
            }
            if let Some(action) =
                mw_net_glue::translate_each(&[*op], mw_net_glue::Window::Inventory).pop()
            {
                if let Some(cmd) = mw_net_glue::window_cmd(action, aim) {
                    out.push(cmd);
                }
            }
        }
        out
    }
}

/// 写回手提篮内容；编码失败（如超字节/字段上限）时回滚玩家背包并丢弃待发操作，防止吞物。
pub(super) fn commit_basket_or_rollback(
    ui: &mut crate::gameui::GameUi,
    adapter: BasketAdapter,
    slot: usize,
    basket_stack: ItemStack,
    pre: mw_items::PlayerInv,
) -> bool {
    match adapter.finish(ui.items(), basket_stack) {
        Ok(updated) => {
            if updated != basket_stack {
                ui.with_survival(|s| s.inv.inv.set(slot, Some(updated)));
            }
            true
        }
        Err(e) => {
            ui.with_survival(|s| *s.inv = pre);
            let _ = ui.take_slot_ops();
            crate::diag::log(
                mw_telemetry::Level::Warn,
                "voxel_ui",
                &format!("手提篮写回失败，已回滚：{e}"),
            );
            false
        }
    }
}

#[cfg(test)]
pub(super) fn test_adapter_with_slot(
    items: &mw_items::ItemRegistry,
    basket_stack: ItemStack,
    slot: usize,
    item: ItemStack,
) -> BasketAdapter {
    let mut adapter = BasketAdapter::new(items, basket_stack, "test").unwrap();
    adapter.slots.set(slot, Some(item));
    adapter
}
