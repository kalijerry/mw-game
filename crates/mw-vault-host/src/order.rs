//! 订单：按网络里摆着的工艺卡算计划，确认后扣料开工，进度随档保存。
//!
//! 每张订单带自己的 [`Engine`] 和 [`Dispatch`]，从下单的终端所在网络取料、回料。
//! 送料收料见 `machines.rs`，对外接口见 `api.rs`。

mod api;
mod fresh;
mod machines;
mod save;
mod view;
pub use api::{OrderState, OrderView, PlanRow, PlanView};

use crate::{ItemNames, VaultNet, VaultOp};
use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry};
use mw_vault::card::{CardBook, CardId, CardKind};
use mw_vault::codec::decode_card;
use mw_vault::dispatch::Dispatch;
use mw_vault::engine::Engine;
use mw_vault::media::Medium;
use mw_vault::processor::Processor;
use mw_vault::Key;
use mw_world::BlockPos;
use std::collections::BTreeSet;

/// 一张订单同时在做的批数。能同时做几张订单由网络的算力决定，见 `mw_mod_vault::Compute`。
const PARALLEL: u32 = 4;
/// 最多保留的订单数，含已结束还没清掉的。
pub(crate) const MAX_ORDERS: usize = 16;
/// 每张订单里唯一那个任务的编号。
pub(crate) const JOB: u64 = 0;

pub(crate) fn processor() -> Processor {
    Processor {
        parallel: PARALLEL,
        item_buffer: u64::MAX,
        fluid_buffer: u64::MAX,
    }
}

pub(crate) struct Order {
    pub id: u64,
    /// 取料、回料走这个终端所在的网络。
    pub term: BlockPos,
    pub key: Key,
    pub qty: u64,
    /// 下单时一共要做的批数。
    pub total: u64,
    /// 撤单时丢掉、没做完的批数。
    pub dropped: u64,
    pub engine: Engine,
    pub dispatch: Dispatch,
}

impl Order {
    /// 还要继续做，或机器里还有料没收回。
    pub(crate) fn live(&self) -> bool {
        self.engine
            .job(JOB)
            .is_some_and(|j| j.state == mw_vault::job::State::Running || !j.flights.is_empty())
    }
}

#[derive(Default)]
pub(crate) struct Orders {
    pub list: Vec<Order>,
    pub next_id: u64,
    /// 本次运行里做完、宿主还没取走的订单号。
    pub finished: Vec<u64>,
}

/// 没人取走时只留最近这么多张。
pub(crate) const FINISHED_KEPT: usize = 256;

impl VaultNet {
    /// 暂停从装配卡制作这种物品。已制物、原卡和已下的订单都保留。
    pub fn suspend_assembly(&mut self, item: ItemId) {
        self.paused_assemblies.insert(item.0);
    }

    /// 仅重放已获准、按现行配方无法恢复的旧下单日志。订单可能把停用配方用作中间步骤。
    pub fn replay_suspended_order(
        &mut self,
        term: BlockPos,
        op: &VaultOp,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> bool {
        let VaultOp::OrderStart { item, qty } = op else {
            return false;
        };
        if self.paused_assemblies.is_empty() || !self.op_target(term, op) {
            return false;
        }
        let Some(id) = items.id(item) else {
            return false;
        };
        let cards = book(self, items, term, &BTreeSet::new(), &|at| {
            machines::neighbor(factory, at).is_some()
        });
        self.submit_order(term, id.0, *qty, cards)
    }
}

/// 终端所在网络里全部能用的卡。`has_machine` 回答供料口旁边有没有能送料的机器。
pub(crate) fn book(
    net: &VaultNet,
    items: &ItemRegistry,
    term: BlockPos,
    paused: &BTreeSet<Key>,
    has_machine: &dyn Fn(BlockPos) -> bool,
) -> CardBook {
    let mut book = CardBook::new();
    let mut next: CardId = 0;
    for pos in net.site().peers_of(term) {
        let Some(provider) = net.providers.get(pos) else {
            continue;
        };
        for bytes in provider.cards.iter().flatten() {
            let Ok(mut card) = decode_card(bytes, &ItemNames(items)) else {
                continue;
            };
            if card.kind == CardKind::Assembly
                && card
                    .outputs
                    .iter()
                    .any(|o| o.medium == Medium::Item && paused.contains(&o.key))
            {
                continue;
            }
            card.id = next;
            next += 1;
            let process = card.kind == CardKind::Process;
            card.machine = (process && has_machine(pos)).then_some(provider.id);
            book.add(card);
        }
    }
    book
}
