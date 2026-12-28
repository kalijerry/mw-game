//! 联机终端页：内容来自服务端，取出和存入只发命令，背包以服务端回来的为准。

mod craft;
mod disk;
mod dispatch;
mod order;
mod pages;
mod predict;
mod provider;

use super::{filter, rows};
use crate::voxel_ui::VoxelUi;
use mw_items::ItemStack;
use mw_net::{PlanAsk, TerminalView, VaultOp, MAX_MOVE_QTY, VAULT_CURSOR};
use mw_play::{VaultFilter, VoxelGame};
use mw_ui::{Screen, UiAction};
use mw_world::{BlockPos, Coord};
mod adopt_remote_vault;

/// 联机终端页的状态。
#[derive(Default)]
pub(crate) struct OnlineTerminal {
    /// 右键了终端，还没向服务端问。
    request: Option<BlockPos>,
    /// 换过液体的导出口。
    port: Option<BlockPos>,
    /// 刚才点导出口时手上拿着东西。
    asked: bool,
    /// 这次问接口只为看加速卡。
    cards: bool,
    /// 手持盘右键了盘架，等盘架内容到了再插：盘架位置和背包格。
    disk: Option<(BlockPos, u16)>,
    /// 手持工艺卡右键了装配台或供料口，等卡位内容到了再放：位置和背包格。
    card: Option<(BlockPos, u16)>,
    /// 正开着的终端：位置、查询条件、最近一次内容。
    open: Option<(BlockPos, VaultFilter, TerminalView)>,
    /// 等着发给服务端的操作。
    ops: Vec<([Coord; 3], VaultOp)>,
    /// 等着服务端算的下单计划。
    plan: Option<PlanAsk>,
    /// BOM 多目标派单预演队列。
    dispatch: Option<dispatch::RemoteDispatchState>,
    /// 要尽快再问一次。
    refresh: bool,
    /// 终端动作产生的本地提示（例如缺少空桶、液体不支持装桶）。
    notice: Option<String>,
    /// 编码终端上最近一次的状态。
    pattern: mw_ui::PatternStatus,
}

impl OnlineTerminal {
    pub(super) fn ask(&mut self, pos: BlockPos) {
        self.request = Some(pos);
    }

    /// 右键导出口：空手换液体，拿着东西指定或取消那种物品；随后查一次现状。
    pub(super) fn use_port(&mut self, pos: BlockPos, item: Option<String>) {
        let asked = item.is_some();
        let op = VaultOp::Gear(match item {
            Some(item) => mw_net::GearOp::PortItem { item },
            None => mw_net::GearOp::PortFluid,
        });
        self.ops.push(([pos.x, pos.y, pos.z], op));
        self.port = Some(pos);
        self.asked = asked;
        self.cards = false;
    }

    /// 装一张功能卡（`slot` 是卡所在背包格），或 `None` 时全部取出。
    pub(super) fn port_cards(&mut self, pos: BlockPos, slot: Option<u16>) {
        let op = VaultOp::Gear(match slot {
            Some(slot) => mw_net::GearOp::PortCardAdd {
                slot,
                card: Default::default(),
            },
            None => mw_net::GearOp::PortCardsTake,
        });
        self.ops.push(([pos.x, pos.y, pos.z], op));
    }

    /// 记忆卡在背包第 `slot` 格：`copy` 时抄下这一格的设置，否则贴上去。
    pub(super) fn memory(&mut self, pos: BlockPos, slot: u16, copy: bool) {
        // 卡的内容由服务端按背包格填写。
        let card = Default::default();
        let op = VaultOp::Gear(match copy {
            true => mw_net::GearOp::MemoryCopy { slot, card },
            false => mw_net::GearOp::MemoryPaste { slot, card },
        });
        self.ops.push(([pos.x, pos.y, pos.z], op));
    }

    /// 便携流体盘和储罐之间搬液体；盘在背包第 `slot` 格。
    pub(super) fn disk_fluid(&mut self, pos: BlockPos, slot: u16, pour: bool) {
        let card = Default::default();
        let op = VaultOp::Gear(mw_net::GearOp::DiskFluid { slot, pour, card });
        self.ops.push(([pos.x, pos.y, pos.z], op));
    }

    /// 查一次接口里的加速卡。
    pub(super) fn show_cards(&mut self, pos: BlockPos) {
        self.port = Some(pos);
        self.asked = false;
        self.cards = true;
    }

    /// 问一次单品巨库的现状；`toggle` 时先切换超量销毁。
    pub(super) fn bulk_look(&mut self, pos: BlockPos, toggle: bool) {
        if toggle {
            let op = VaultOp::Gear(mw_net::GearOp::BulkVoid);
            self.ops.push(([pos.x, pos.y, pos.z], op));
        }
        self.port = Some(pos);
    }

    pub(super) fn bulk_lock(&mut self, pos: BlockPos, item: Option<String>) {
        let op = VaultOp::Gear(mw_net::GearOp::BulkLock { item });
        self.ops.push(([pos.x, pos.y, pos.z], op));
        self.port = Some(pos);
    }

    pub(super) fn set_notice(&mut self, msg: String) {
        self.notice = Some(msg);
    }
}

impl VoxelUi {
    /// 排一条存入命令。附加数据太大、记不下的物品网络不收。
    fn store_online(
        &mut self,
        game: &VoxelGame,
        at: [Coord; 3],
        slot: u16,
        stack: Option<ItemStack>,
        most: u32,
    ) {
        let items = game.items();
        let Some(stack) = stack else {
            return;
        };
        let key = items.resource_key(stack);
        let Some(item) = key.and_then(|k| items.resource_name(k)) else {
            return;
        };
        let op = VaultOp::Put {
            slot,
            item,
            qty: stack.count.min(most).min(MAX_MOVE_QTY),
        };
        self.online_terminal.ops.push((at, op));
        self.predict_put(game, slot, &stack, stack.count.min(most).min(MAX_MOVE_QTY));
    }
}

fn all() -> VaultFilter {
    VaultFilter {
        items: true,
        fluids: true,
        ..VaultFilter::default()
    }
}

fn shown(game: &VoxelGame, view: &TerminalView, f: &VaultFilter) -> Vec<mw_ui::VaultRow> {
    let lines = view
        .lines
        .iter()
        .map(|l| (l.key.as_str(), l.fluid, l.count, l.craftable));
    rows(game.online_vault_lines(lines, f))
}

impl VoxelUi {
    /// 本帧要向服务端问的终端。
    pub(crate) fn take_vault_request(&mut self) -> Option<BlockPos> {
        self.online_terminal.request.take()
    }

    /// 这次问接口只为看加速卡。
    pub(crate) fn port_cards_asked(&self) -> bool {
        self.online_terminal.cards
    }

    /// 换过液体、等命令落定后要问一次的导出口。
    pub(crate) fn port_asked(&self) -> bool {
        self.online_terminal.asked
    }

    pub(crate) fn take_port_query(&mut self) -> Option<BlockPos> {
        self.online_terminal.port.take()
    }

    /// 本帧要发的操作。
    pub(crate) fn take_vault_ops(&mut self) -> Vec<([Coord; 3], VaultOp)> {
        std::mem::take(&mut self.online_terminal.ops)
    }

    /// 查询要带的计划请求。
    pub(crate) fn online_plan_ask(&self) -> Option<PlanAsk> {
        self.online_terminal.plan.clone()
    }

    /// 本帧是否要立刻再问一次。
    pub(crate) fn take_vault_refresh(&mut self) -> bool {
        std::mem::take(&mut self.online_terminal.refresh)
    }

    /// 取走终端动作产生的提示。
    pub(crate) fn take_vault_notice(&mut self) -> Option<String> {
        self.online_terminal.notice.take()
    }

    /// 正开着的联机终端（含它的下单窗口）；页面已经关掉就清掉状态。
    pub(crate) fn online_vault_pos(&mut self) -> Option<BlockPos> {
        if !matches!(
            self.ui.ui.screen,
            Screen::Vault(_)
                | Screen::Order(_)
                | Screen::Drive(_)
                | Screen::Pattern(_)
                | Screen::Providers(_)
                | Screen::Cabinet(_)
        ) {
            self.online_terminal.open = None;
            self.online_terminal.plan = None;
            self.online_terminal.dispatch = None;
        }
        self.online_terminal.open.as_ref().map(|o| o.0)
    }
}

#[cfg(test)]
mod craft_tests;
#[cfg(test)]
mod tests;
