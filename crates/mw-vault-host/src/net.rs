//! 库网状态本体与存档。

use crate::order;
use mw_items::ItemRegistry;
use mw_mod_vault::{Compute, Network};
use mw_save::paged::{is_page_directory, PageLedger};
use mw_save::paged_entries::{read_entries, write_entries};
use mw_save::{decode_entries, StateStore};
use mw_vault::media::Medium;
use mw_vault::terminal::{Entry, Terminal};
use mw_vault::Key;
use mw_vault_site::Providers;
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;
mod load_state;

/// 盘架状态在存档里的域名。
const RACKS_DOMAIN: &str = "vault-racks";
/// 工艺卡状态在存档里的域名。
const CARDS_DOMAIN: &str = "vault-cards";
const ORDERS_DOMAIN: &str = "vault-orders";
/// 线缆断面在存档里的域名。
const CUTS_DOMAIN: &str = "vault-cuts";
/// 常备库存规则在存档里的域名。
const KEEP_DOMAIN: &str = "vault-keep";
/// 导出口指定的物品在存档里的域名。
const PORTS_DOMAIN: &str = "vault-ports";

/// 一个世界里的库网状态：拓扑、盘架、工艺卡、订单和待退还的盘。
pub struct VaultNet {
    pub(crate) network: Network,
    /// 拆盘架得到、背包暂时放不下的盘，下一帧再给玩家。
    pub(crate) pending: Vec<crate::disks::Pending>,
    /// 装配台和供料口里的工艺卡。
    pub(crate) providers: Providers,
    /// 本次运行中启用阻塞模式的供料口。
    pub(crate) blocking_feed_ports: BTreeSet<BlockPos>,
    pub(crate) orders: order::Orders,
    pub(crate) keeps: crate::keep::Keeps,
    /// 跨维度供料记在这张网上的事。
    pub(crate) supply: crate::supply::Supply,
    /// 导入口和导出口的设置与节拍。
    pub(crate) ports: crate::ports::Ports,
    /// 库存信号口指定的物品与强度。
    pub(crate) signals: crate::signal_port::Signals,
    /// 替调度控制器下的订单号，做完就清掉。不进存档。
    pub(crate) topped: std::collections::BTreeSet<u64>,
    /// 随身终端的绑定与电量。
    pub(crate) pockets: crate::pocket::Pockets,
    /// 成批机器搬运的节拍与两种接口的方块编号。
    pub(crate) machine_ports_ms: u64,
    pub(crate) port_blocks: [Option<mw_world::BlockId>; 2],
    /// 订单的算力排队，不进存档。
    pub(crate) compute: Compute,
    /// 下一次回收要核对的盘架位置。
    pub(crate) suspects: crate::suspects::Suspects,
    /// 盘架分页域最后一次写出或读入的记录。
    pages: PageLedger,
    /// 通用机柜。
    pub(crate) racked: crate::cabinets::Racked,
    /// 厂房给的算力，与机柜一起交给网络归区。
    pub(crate) halls: std::collections::BTreeMap<BlockPos, (BlockPos, mw_vault::compute::Supply)>,
}

fn name_of(items: &ItemRegistry) -> impl Fn(Key) -> Option<String> + '_ {
    |k| items.resource_name(k)
}

impl std::ops::Deref for VaultNet {
    type Target = Network;

    fn deref(&self) -> &Network {
        &self.network
    }
}

impl std::ops::DerefMut for VaultNet {
    // 外部可能借此直接改盘位，下一次回收把全部盘架核对一遍。
    fn deref_mut(&mut self) -> &mut Network {
        self.suspects.mark_all();
        &mut self.network
    }
}

impl VaultNet {
    /// 空的库网状态；`blocks` 用来认出库网方块。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            network: Network::new(blocks),
            pending: Vec::new(),
            providers: Providers::default(),
            blocking_feed_ports: BTreeSet::new(),
            orders: Default::default(),
            keeps: Default::default(),
            supply: Default::default(),
            ports: Default::default(),
            signals: Default::default(),
            topped: Default::default(),
            pockets: Default::default(),
            machine_ports_ms: 0,
            port_blocks: Self::port_block_ids(blocks),
            compute: Compute::default(),
            suspects: Default::default(),
            pages: PageLedger::default(),
            racked: crate::cabinets::Racked::new(blocks),
            halls: Default::default(),
        }
    }

    /// 按在线且没做完的订单推进算力排队；一张都没有时也要走一次，归还做完的位子。
    pub(crate) fn tick_compute(&mut self, dt_ms: u64) {
        let site = self.network.site();
        let wanted: Vec<(u64, BlockPos)> = self
            .orders
            .list
            .iter()
            .filter(|o| o.live() && site.online(o.term))
            .map(|o| (o.id, o.term))
            .collect();
        self.compute.update(site, dt_ms, &wanted);
    }

    /// 世界事件入账。`devices` 更新布局；`all` 是未过滤的事件，记下哪些盘架可能已经不在了。
    pub fn apply(&mut self, world: &World, devices: &[WorldEvent], all: &[WorldEvent]) {
        self.network.apply(world, devices);
        if self.racked.apply(all) {
            self.sync_cabinets();
        }
        self.suspects.note(self.network.racks(), all);
        self.ports.forget(all);
        self.signals.forget(all);
        if !self.blocking_feed_ports.is_empty() {
            for event in all {
                if let WorldEvent::BlockChanged { pos, .. } = *event {
                    self.blocking_feed_ports.remove(&pos);
                }
            }
        }
    }

    /// 不触发重新标记地借出库网，只供对照测试。
    #[doc(hidden)]
    pub fn network_mut_for_test(&mut self) -> &mut Network {
        &mut self.network
    }

    /// 取走要核对的盘架位置，不触发重新标记。
    pub(crate) fn take_suspects(&mut self) -> Vec<BlockPos> {
        self.suspects.take(self.network.racks())
    }

    /// 取走一个盘架上的全部盘，不触发重新标记。
    pub(crate) fn take_rack(&mut self, pos: BlockPos) -> Vec<mw_vault_site::Disk> {
        self.network.racks().take_all(pos)
    }

    /// 终端上看到的条目，`name` 给出显示名（排序与搜索用）。权限表接入后在这里传入操作者。
    pub fn entries(
        &mut self,
        term: BlockPos,
        view: &Terminal,
        name: &dyn Fn(Medium, Key) -> String,
    ) -> Option<Vec<Entry>> {
        self.network.entries(term, view, &|m, k| name(m, k))
    }

    /// 写出全部库网存档域，返回失败说明。
    pub fn save_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let mut failed = Vec::new();
        if let Err(e) = self.save_racks(store, items) {
            failed.push(format!("{RACKS_DOMAIN}：{e}"));
        }
        if let Err(e) = store.write_state(CARDS_DOMAIN, &self.providers.save()) {
            failed.push(format!("{CARDS_DOMAIN}：{e}"));
        }
        let orders = self.orders.save(items);
        if let Err(e) = orders.and_then(|b| {
            let written = store.write_state(ORDERS_DOMAIN, &b);
            written.map_err(|e| e.to_string())
        }) {
            failed.push(format!("{ORDERS_DOMAIN}：{e}"));
        }
        if let Err(e) = store.write_state(KEEP_DOMAIN, &self.keeps.save(items)) {
            failed.push(format!("{KEEP_DOMAIN}：{e}"));
        }
        if let Err(e) = store.write_state(PORTS_DOMAIN, &self.ports.save(items)) {
            failed.push(format!("{PORTS_DOMAIN}：{e}"));
        }
        self.save_supply(store, items, &mut failed);
        self.save_signals(store, items, &mut failed);
        self.save_pockets(store, &mut failed);
        if let Err(e) = store.write_state(CUTS_DOMAIN, &self.network.save_cuts()) {
            failed.push(format!("{CUTS_DOMAIN}：{e}"));
        }
        if let Err(e) = self.save_pending(items, store) {
            failed.push(e);
        }
        if let Err(e) = self.save_cabinets(store) {
            failed.push(format!("机柜：{e}"));
        }
        failed
    }
}
