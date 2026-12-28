//! 联机玩家对库网的写操作与执行入口。编解码见 `op_codec.rs` 与 `craft_codec.rs`。
//!
//! 下单与撤单只动库网；存入与取出的背包一侧由调用方处理，这里只改库存，
//! 并且要么按给定数量整笔完成，要么什么都不改。

use crate::{GearOp, VaultNet};
use mw_factory_host::FactoryState;
use mw_items::ItemRegistry;
use mw_vault::media::Medium;
use mw_vault_site::Role;
use mw_world::{BlockPos, Face};

/// 一张订单最多做的数量。
pub const MAX_ORDER_QTY: u64 = 1_000_000;
/// 一次存取最多的件数。
pub const MAX_MOVE_QTY: u32 = 4096;
/// [`VaultOp::Put`] 的格号取这个值时，扣的是光标而不是背包格。
pub const VAULT_CURSOR: u16 = u16::MAX;

/// 一个写操作，作用在某个终端上。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultOp {
    /// 下单做 `qty` 个 `item`。
    OrderStart {
        /// 物品登记键。
        item: String,
        /// 数量，1 到 [`MAX_ORDER_QTY`]。
        qty: u64,
    },
    /// 撤单或清掉已结束的订单。
    OrderCancel {
        /// 订单号。
        id: u64,
    },
    /// 从网络取 `qty` 个 `item` 到背包。
    Take {
        /// 物品登记键。
        item: String,
        /// 件数，1 到 [`MAX_MOVE_QTY`]。
        qty: u32,
    },
    /// 把背包第 `slot` 格里的 `qty` 个 `item` 存进网络。
    Put {
        /// 主背包格序号；[`VAULT_CURSOR`] 表示从光标上拿着的那堆里存。
        slot: u16,
        /// 物品登记键，须与该格一致。
        item: String,
        /// 件数，1 到 [`MAX_MOVE_QTY`]。
        qty: u32,
    },
    /// 盘和工艺卡的操作。
    Gear(GearOp),
    /// 让 `item` 保持不少于 `target` 个；用撤单停掉。
    Keep {
        /// 物品登记键。
        item: String,
        /// 目标数量，1 到 [`MAX_ORDER_QTY`]。
        target: u64,
    },
    /// 工程单位一趟取走的各种料。只由服务端发起，玩家发来的一律拒绝。
    Draw {
        /// 物品登记键与件数，每种至多一行。
        items: Vec<(String, u32)>,
    },
    /// 跨维度供料的一步，作用在打包器或拆包器上。只由服务端发起，玩家发来的一律拒绝。
    Supply(crate::SupplyOp),
    /// 在终端的合成区做成品：料从网络里扣，成品进背包。整件事由服务端拆成 [`VaultOp::Draw`] 和背包差量，
    /// 库网自己不认它。
    Craft {
        /// 3×3 摆放，行优先，每格一个物品登记键。
        pattern: Box<[Option<String>; 9]>,
        /// 连续做到材料用完或背包放不下。
        all: bool,
    },
    /// 扳手断开或接回线缆的一面；作用在线缆上而不是终端。
    CutFace {
        /// 面的序号，即 `mw_world::Face::ALL` 的下标。
        face: u8,
    },
    /// 用背包第 `slot` 格里的空桶从网络取出 `buckets` 桶液体。
    TakeFluid {
        /// 空桶所在的背包格序号。
        slot: u16,
        /// 液体登记键。
        fluid: String,
        /// 桶数，1 到 [`MAX_MOVE_QTY`]。
        buckets: u32,
    },
    /// 在终端执行单条合成格配方（支持库网 + 玩家背包联合取料，终端坐标由外层命令承载）。
    CraftRecipe {
        /// 配方稳定标识。
        recipe_id: String,
        /// 批次数，1 到 [`crate::MAX_CRAFT_BATCHES`]。
        batches: u32,
        /// 为真时库网不足部分从玩家背包/行囊补足。
        pull_player: bool,
    },
    /// 在终端自底向上执行多步连锁合成（终端坐标由外层命令承载）。
    ChainCraft {
        /// 拓扑有序步骤 `(recipe_id, batches)`。
        steps: Vec<(String, u32)>,
        /// 为真时库网不足部分从玩家背包/行囊补足。
        pull_player: bool,
    },
}

impl VaultNet {
    /// `at` 处能不能做这个操作：盘和卡认各自的方块，断面认线缆，其余认在线的终端。
    pub fn op_target(&mut self, at: BlockPos, op: &VaultOp) -> bool {
        match op {
            VaultOp::Gear(gear) => self.gear_target(at, gear),
            VaultOp::Supply(_) => self.is_depot(at),
            VaultOp::CutFace { .. } => matches!(self.site().role_at(at), Some(Role::Line(..))),
            _ => self.is_terminal(at) && self.site().online(at),
        }
    }

    /// 在终端 `term` 上执行一个操作。返回 `false` 时状态没有变化。
    pub fn apply_op(
        &mut self,
        term: BlockPos,
        op: &VaultOp,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> bool {
        if let VaultOp::Gear(gear) = op {
            return self.gear_apply(term, gear, items);
        }
        if let VaultOp::CutFace { face } = op {
            let face = Face::ALL.get(usize::from(*face));
            return face.is_some_and(|&f| self.toggle_cut(term, f).is_some());
        }
        if let VaultOp::Supply(step) = op {
            return self.supply_apply(term, step, items);
        }
        if !self.site().online(term) {
            return false;
        }
        match op {
            VaultOp::Gear(_)
            | VaultOp::Supply(_)
            | VaultOp::CutFace { .. }
            | VaultOp::Craft { .. }
            | VaultOp::CraftRecipe { .. }
            | VaultOp::ChainCraft { .. } => false,
            VaultOp::OrderStart { item, qty } => items
                .id(item)
                .is_some_and(|id| self.start_order(term, id.0, *qty, items, factory)),
            VaultOp::Keep { item, target } => items
                .id(item)
                .is_some_and(|id| self.keep_stock(term, id.0, *target)),
            VaultOp::OrderCancel { id } => {
                if self.stop_keep(*id) {
                    return true;
                }
                let found = self.orders.list.iter().any(|o| o.id == *id);
                if found {
                    self.cancel_order(term, *id);
                }
                found
            }
            VaultOp::Take { item, qty } => self.take_exact(term, item, *qty, items),
            VaultOp::TakeFluid { fluid, buckets, .. } => {
                self.take_fluid_exact(term, fluid, *buckets, factory)
            }
            VaultOp::Draw { items: rows } => {
                for (i, (item, qty)) in rows.iter().enumerate() {
                    if self.take_exact(term, item, *qty, items) {
                        continue;
                    }
                    // 刚取出的放回原处。
                    for (item, qty) in &rows[..i] {
                        if let Some(key) = items.resource_id(item) {
                            self.put(term, Medium::Item, key, u64::from(*qty));
                        }
                    }
                    return false;
                }
                true
            }
            VaultOp::Put { item, qty, .. } => {
                let Some(key) = items.resource_id(item) else {
                    return false;
                };
                let n = u64::from(*qty);
                match self.put(term, Medium::Item, key, n) {
                    Some(Ok(put)) if put == n => true,
                    Some(Ok(put)) => {
                        self.take(term, Medium::Item, key, put, put);
                        false
                    }
                    _ => false,
                }
            }
        }
    }
}
