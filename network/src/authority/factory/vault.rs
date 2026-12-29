//! 库网在服务端的运行：跟着工厂镜像记摆放、按游戏时间推进订单、随存档域读写。
//!
//! 状态与规则在 `mw-vault-host`，与单机同一份。玩家对库网的命令和查询还没有接入。

mod external;
mod ports;
mod probe;
mod stage;
use super::FactoryHost;
use crate::authority::handoff_hook::Part;
use crate::authority::pack_wire::Tables;
use crate::authority::state::{qualify, split_qualified, AuthorityState};
use crate::cells;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_runtime::PackPlan;
use mw_save::{DirStore, StateStore};
use mw_vault_host::{BagMove, GearEnv, GearOp, PlanAsk, RemotePage, TerminalView};
use mw_vault_host::{VaultNet, VaultOp};
use mw_world::{BlockId, BlockRegistry};
use mw_world::{BlockPos, ChunkPos, Registry, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod blocks;
mod supply;
mod vault_apply;
mod web;
pub(in crate::authority) use vault_apply::current_rev;
pub(in crate::authority) use vault_apply::redo;

pub(super) struct ServerVault {
    net: VaultNet,
    items: ItemRegistry,
    recipes: Arc<RecipeRegistry>,
    /// 装配台与供料口的方块编号。
    providers: [Option<BlockId>; 2],
    /// 导入口与导出口的方块编号。
    ports: [Option<BlockId>; 2],
    point: Option<BlockId>,
    /// 查询供料终端时认方块名用。
    blocks: blocks::Defs,
    /// 写操作计数，随存档写出；崩溃重放按它判断日志记录是否已含。
    rev: u64,
}

/// 库网写操作在交接日志里的域名。
pub(in crate::authority) const VAULT_JOURNAL: &str = "base:authority-vault";
const REV_STATE: &str = "authority-vault-rev";

impl FactoryHost {
    /// 下一张库网订单的号；没有库网时为零。
    pub(in crate::authority) fn vault_next_order(&self) -> u64 {
        self.vault.as_ref().map_or(0, |v| v.net.next_order_id())
    }

    /// 取走做完的库网订单号。
    pub(in crate::authority) fn take_finished_orders(&mut self) -> Vec<u64> {
        let vault = self.vault.as_mut();
        vault.map_or_else(Vec::new, |v| v.net.take_finished_orders())
    }

    /// 装配计划带库网包时建库网。存档域读不出就不装配，免得下次存档把原数据写成空的。
    pub(super) fn open_vault(
        &mut self,
        plan: &PackPlan,
        registry: &Registry,
        tables: &Tables,
        store: &mut DirStore,
    ) {
        if !plan.contains("vault") {
            return;
        }
        // 与工厂同一张物品表另取一份，编号一致。
        let items = tables.items.fresh();
        let mut net = VaultNet::new(registry);
        let mut failed = net.load_state(store, &items);
        let rev = match store.read_state(REV_STATE) {
            Ok(None) => 0,
            Ok(Some(b)) => match b.as_slice().try_into() {
                Ok(b) => u64::from_le_bytes(b),
                Err(_) => {
                    failed.push(format!("{REV_STATE}：长度不对"));
                    0
                }
            },
            Err(e) => {
                failed.push(format!("{REV_STATE}：{e}"));
                0
            }
        };
        if failed.is_empty() {
            let providers =
                ["base:vault_assembler", "base:vault_port_feed"].map(|n| registry.lookup(n));
            self.vault = Some(ServerVault {
                net,
                items,
                recipes: Arc::clone(&tables.recipes),
                providers,
                ports: ["base:vault_port_in", "base:vault_port_out"].map(|n| registry.lookup(n)),
                point: registry.lookup(mw_vault_host::POINT_BLOCK),
                blocks: blocks::Defs::copy(registry),
                rev,
            });
        } else {
            eprintln!(
                "mw-network: 库网未装配，存档域读不出：{}",
                failed.join("、")
            );
        }
    }

    /// `pos` 处是在线的库网终端时，给出终端内容。
    pub(in crate::authority) fn vault_view_with(
        &mut self,
        pos: [Coord; 3],
        plan: Option<PlanAsk>,
        external: &BTreeMap<u32, u64>,
    ) -> Option<TerminalView> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_mut()?;
        let mut page = v.net.remote_page(at, &v.items, &self.mirror, &v.blocks);
        if let Some(RemotePage::Port { fluid, .. }) = page.as_mut() {
            let key = v.net.port_fluid(at);
            let key = key.and_then(|k| self.state.industry.fluid_key(k));
            *fluid = key.unwrap_or_default().to_owned();
        }
        let rename_card = |c: &mut mw_vault_host::RemoteCard| {
            for row in c.fluid_inputs.iter_mut().chain(&mut c.fluid_outputs) {
                if let Ok(id) = row.0.parse::<u32>() {
                    if let Some(key) = self.state.industry.fluid_key(id) {
                        row.0 = key.to_owned();
                    }
                }
            }
        };
        match page.as_mut() {
            Some(RemotePage::Providers(groups)) => {
                for g in groups {
                    for card in g.cards.iter_mut().flatten() {
                        rename_card(card);
                    }
                }
            }
            Some(RemotePage::Provider { group, .. }) => {
                for card in group.cards.iter_mut().flatten() {
                    rename_card(card);
                }
            }
            _ => {}
        }
        if page.as_ref().is_some_and(RemotePage::stands_alone) {
            return Some(TerminalView {
                page,
                disks: v.net.disk_use(at),
                ..TerminalView::default()
            });
        }
        // 装配台、供料口和接口的页面不需要终端的库存清单。
        if !v.net.is_terminal(at) {
            return None;
        }
        let mut view =
            v.net
                .terminal_view(at, &v.items, &self.mirror, Some(&mut self.state), external)?;
        view.plan = plan.and_then(|ask| v.net.remote_plan(at, ask, &v.items, Some(&self.state)));
        view.page = page;
        Some(view)
    }

    #[cfg(test)]
    pub(in crate::authority) fn vault_view(
        &mut self,
        pos: [Coord; 3],
        plan: Option<PlanAsk>,
    ) -> Option<TerminalView> {
        self.vault_view_with(pos, plan, &BTreeMap::new())
    }

    /// `pos` 处方块里还存着盘、卡或部件。
    pub(in crate::authority) fn vault_holds(&mut self, pos: [Coord; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_mut().is_some_and(|v| v.net.holds_items(at))
    }

    /// `pos` 处方块里还存着拆的时候掉不出来的东西。
    pub(in crate::authority) fn vault_stuck(&mut self, pos: [Coord; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_mut();
        v.is_some_and(|v| v.net.holds_stuck_items(at))
    }

    /// `pos` 处接口或接入点里装着的功能卡，按物品键逐张列出。
    pub(in crate::authority) fn vault_cards(&self, pos: [Coord; 3]) -> Vec<&'static str> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_ref();
        v.map_or_else(Vec::new, |v| v.net.cards_at(at))
    }

    /// `pos` 处是在线的库网终端。
    pub(in crate::authority) fn vault_online(&mut self, pos: [Coord; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_mut();
        v.is_some_and(|v| v.net.is_terminal(at) && v.net.site().online(at))
    }

    /// 终端 `pos` 所在网络里各物品的现货，按物品键。
    pub(in crate::authority) fn vault_stock(
        &mut self,
        pos: [Coord; 3],
    ) -> Option<BTreeMap<String, u32>> {
        let v = self.vault.as_mut()?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        v.net.item_stock(at, &v.items)
    }

    /// 库网方块所在的区块。
    pub(super) fn vault_chunks(&self) -> Option<BTreeSet<ChunkPos>> {
        self.vault.as_ref().map(|v| v.net.chunks())
    }

    /// 库网写操作计数；没有库网为 0。
    pub(in crate::authority) fn vault_rev(&self) -> u64 {
        self.vault.as_ref().map_or(0, |v| v.rev)
    }

    /// `pos` 能接这个写操作：盘架操作要是盘架，其余要是在线终端。
    pub(in crate::authority) fn vault_ready(&mut self, pos: [Coord; 3], op: &VaultOp) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_mut().is_some_and(|v| v.net.op_target(at, op))
    }

    /// 盘和卡操作里背包的变化；做不成时为 `None`。
    pub(in crate::authority) fn vault_gear_bag(
        &mut self,
        pos: [Coord; 3],
        op: &GearOp,
    ) -> Option<BagMove> {
        let v = self.vault.as_mut()?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let tank = mw_vault_host::tank_now(&mut self.state, &self.mirror, at);
        let shop = &self.state.industry.shop;
        let fluid_id = |k: &str| shop.fluid_id(k);
        let env = GearEnv {
            tank,
            items: &v.items,
            recipes: &v.recipes,
            world: &self.mirror,
            assembler: v.providers[0],
            feed_port: v.providers[1],
            ports: v.ports,
            point: v.point,
            fluid_id: Some(&fluid_id),
        };
        v.net
            .gear_bag(BlockPos::new(pos[0], pos[1], pos[2]), op, &env)
    }
}

#[cfg(test)]
mod tests;
