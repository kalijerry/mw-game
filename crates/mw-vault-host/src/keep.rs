//! 常备库存：某种物品在网络里低于目标数量时自动下单补齐。
//!
//! 规则记在下规则的终端上，同一张网络里一种物品只有一条。按游戏时间每秒核对一次，
//! 一条规则同时只挂一张自动订单；做完的自动订单当场清掉，不占订单位子。
//! 料不够做满差额时按一半、再一半地下，一件也做不出就记为缺料，下一秒再试。

use mw_items::{ItemId, ItemRegistry};
use mw_save::{Reader, Writer};
use mw_vault::media::Medium;
use mw_vault::restock::{Commitments, Restock};
use mw_vault::vault::Stock;
use mw_vault::Key;
use mw_world::BlockPos;

use crate::{OrderState, OrderView, VaultNet};
use mw_factory_host::FactoryState;

/// 核对间隔（游戏时间毫秒）。
const PERIOD_MS: u64 = 1000;
/// 常备规则条数上限，只为让存档与联机消息有界。
pub const MAX_KEEPS: usize = 64;
const VERSION: u32 = 1;

struct Keep {
    id: u64,
    term: BlockPos,
    key: Key,
    target: u64,
    /// 正在替这条规则做的订单号。
    order: Option<u64>,
    /// 上次核对时一件也下不出。不进存档。
    short: bool,
}

#[derive(Default)]
pub(crate) struct Keeps {
    list: Vec<Keep>,
    elapsed_ms: u64,
}

impl Keeps {
    pub(crate) fn save(&self, items: &ItemRegistry) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(VERSION).u64(self.elapsed_ms);
        w.u32(self.list.len() as u32);
        for k in &self.list {
            let name = if (k.key as usize) < items.len() {
                items.get(ItemId(k.key)).key.as_str()
            } else {
                ""
            };
            w.u64(k.id).pos(k.term);
            w.bytes(name.as_bytes()).u64(k.target);
            w.u64(k.order.map_or(0, |o| o + 1));
        }
        w.finish()
    }

    pub(crate) fn load(bytes: &[u8], items: &ItemRegistry) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u32()? != VERSION {
            return Err("常备库存存档版本不认识".into());
        }
        let elapsed_ms = r.u64()?;
        let n = r.u32()? as usize;
        if n > MAX_KEEPS {
            return Err("常备规则条数超限".into());
        }
        let mut list = Vec::new();
        for _ in 0..n {
            let id = r.u64()?;
            let term = r.pos()?;
            let name = String::from_utf8(r.bytes()?.to_vec()).map_err(|e| e.to_string())?;
            let target = r.u64()?;
            let order = r.u64()?.checked_sub(1);
            // 物品已经不存在的规则直接丢掉。
            let Some(key) = items.id(&name) else {
                continue;
            };
            list.push(Keep {
                id,
                term,
                key: key.0,
                target,
                order,
                short: false,
            });
        }
        if !r.is_empty() {
            return Err("常备库存存档末尾有多余数据".into());
        }
        Ok(Self { list, elapsed_ms })
    }
}

impl VaultNet {
    pub(crate) fn same_net(&self, a: BlockPos, b: BlockPos) -> bool {
        let site = self.site();
        a == b || site.net_of(a).is_some_and(|n| Some(n) == site.net_of(b))
    }

    /// 让 `term` 所在网络里的 `item` 保持不少于 `target` 个。已有规则就改目标。
    /// 终端不在线、目标为零或规则太多时返回 `false`。
    pub fn keep_stock(&mut self, term: BlockPos, item: Key, target: u64) -> bool {
        if target == 0 || !self.site().online(term) {
            return false;
        }
        let found =
            (self.keeps.list.iter()).position(|k| k.key == item && self.same_net(term, k.term));
        if let Some(i) = found {
            self.keeps.list[i].target = target;
            self.keeps.list[i].term = term;
            return true;
        }
        if self.keeps.list.len() >= MAX_KEEPS {
            return false;
        }
        let id = self.orders.next_id;
        self.orders.next_id += 1;
        self.keeps.list.push(Keep {
            id,
            term,
            key: item,
            target,
            order: None,
            short: false,
        });
        true
    }

    /// 停掉常备规则。`id` 可以是规则号，也可以是它挂着的自动订单号；
    /// 前者返回 `true`，订单照常做完。
    pub(crate) fn stop_keep(&mut self, id: u64) -> bool {
        let list = &mut self.keeps.list;
        if let Some(i) = list.iter().position(|k| k.id == id) {
            list.remove(i);
            return true;
        }
        // 撤掉自动订单等于不要再补了，否则下一秒又会下一张。
        list.retain(|k| k.order != Some(id));
        false
    }

    pub(crate) fn tick_keeps(
        &mut self,
        dt_ms: u64,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) {
        if self.keeps.list.is_empty() {
            self.keeps.elapsed_ms = 0;
            return;
        }
        self.keeps.elapsed_ms += dt_ms;
        if self.keeps.elapsed_ms < PERIOD_MS {
            return;
        }
        self.keeps.elapsed_ms %= PERIOD_MS;
        for i in 0..self.keeps.list.len() {
            self.check_keep(i, items, factory);
        }
    }

    fn check_keep(&mut self, i: usize, items: &ItemRegistry, factory: Option<&FactoryState>) {
        let k = &self.keeps.list[i];
        let (term, key, target, current) = (k.term, k.key, k.target, k.order);
        if !self.site().online(term) {
            return;
        }
        if let Some(at) = self.orders.list.iter().position(|o| Some(o.id) == current) {
            let o = &self.orders.list[at];
            if o.live() || !o.engine.overflow.is_empty() {
                return;
            }
            self.orders.list.remove(at);
        }
        self.keeps.list[i].order = None;
        let id = self.orders.next_id;
        let placed = self.order_up_to(term, key, target, items, factory);
        if placed == Some(true) {
            self.keeps.list[i].order = Some(id);
        }
        self.keeps.list[i].short = placed == Some(false);
    }

    /// `at` 所在网络里各条常备规则的物品、目标和上次是不是一件也做不出。
    pub(crate) fn keeps_at(&self, at: BlockPos) -> impl Iterator<Item = (Key, u64, bool)> + '_ {
        let mine = self
            .keeps
            .list
            .iter()
            .filter(move |k| self.same_net(at, k.term));
        mine.map(|k| (k.key, k.target, k.short))
    }

    /// 调度控制器和统筹台的补单，返回缺的这些有没有在做（或本来就不缺）：在终端认得出的格子里找一台在线终端，把现存加在途补到目标。
    pub(crate) fn top_up(
        &mut self,
        want: &mw_factory_host::Restock,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> bool {
        let Some(&term) = want.cells.iter().find(|&&c| self.site().online(c)) else {
            return false;
        };
        let topped = &mut self.topped;
        self.orders.list.retain(|o| {
            let done = !o.live() && o.engine.overflow.is_empty();
            !(done && topped.remove(&o.id))
        });
        let id = self.orders.next_id;
        let placed = self.order_up_to(term, want.item, want.target, items, factory);
        if placed == Some(true) {
            self.topped.insert(id);
        }
        placed != Some(false)
    }

    /// 现存加在途不到 `target` 就下差额；料不够时一半再一半地下。
    /// 返回下没下成；不缺或终端没有库存视图时为 `None`。
    pub(crate) fn order_up_to(
        &mut self,
        term: BlockPos,
        key: Key,
        target: u64,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> Option<bool> {
        let requested = (self.orders.list.iter())
            .filter(|o| o.live() && o.key == key && self.same_net(term, o.term))
            .map(|o| o.qty)
            .sum();
        let stock = self.stock(term)?.total(Medium::Item, key);
        let commitments = Commitments {
            requested,
            ..Default::default()
        };
        let rule = Restock {
            target,
            cap: crate::MAX_ORDER_QTY,
        };
        let mut n = rule.order(stock, &commitments);
        if n == 0 {
            return None;
        }
        while n > 0 && !self.start_order(term, key, n, items, factory) {
            n /= 2;
        }
        Some(n > 0)
    }

    /// 常备规则在订单列表里的行：进度是现有数量对目标数量。
    pub(crate) fn keep_views(&mut self, term: BlockPos) -> Vec<OrderView> {
        let rows: Vec<_> = (self.keeps.list.iter())
            .map(|k| (k.id, k.term, k.key, k.target, k.short))
            .collect();
        rows.into_iter()
            .map(|(id, at, item, target, short)| {
                let online = self.site().online(at);
                let at = if online { at } else { term };
                let have = self.stock(at).map_or(0, |s| s.total(Medium::Item, item));
                let state = match (online, short) {
                    (false, _) => OrderState::Offline,
                    (true, true) => OrderState::KeepShort,
                    (true, false) => OrderState::Keeping,
                };
                OrderView {
                    id,
                    item,
                    qty: target,
                    done: have.min(target),
                    total: target,
                    state,
                }
            })
            .collect()
    }
}
