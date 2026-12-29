//! 盘、工艺卡和机柜的联机操作：插盘取盘、写卡、放卡取卡、机柜插拔。
//!
//! 每个操作分两步：[`VaultNet::gear_bag`] 只读地核对并给出背包要交出和收到什么，
//! [`VaultNet::gear_apply`] 改库网。日志里记的是带上物品内容的操作，重放只靠它自己。

mod cabinet;
mod carried;
mod draft;
mod wire;
mod wire_draft;

pub use carried::Carried;
pub use draft::DraftNames;

use crate::{card_stack, disk_stack, read_card, stack_disk, written_card_with};
use crate::{Role, VaultNet, CARD_ENTRY};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_vault::card::CardKind;
use mw_vault::channels::DeviceKind;
use mw_vault::media::Medium;
use mw_vault_site::{CARD_SLOTS, SLOTS};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, Coord};
mod disk_setting;
mod gear_bag;

const BLANK: &str = "vault_rcard_blank";

/// 盘、卡和机柜的操作。盘架与机柜操作作用在那一格上，其余作用在终端格上。
///
/// 客户端只给背包格号；`disk`、`stack` 留空，由服务端按该格内容填写。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GearOp {
    /// 把背包第 `slot` 格的盘插进盘架。
    RackInsert {
        /// 主背包格序号。
        slot: u16,
        /// 插进哪个盘位。
        bay: u8,
        /// 盘的内容，服务端填写。
        disk: Carried,
    },
    /// 从盘架的一个盘位取出盘。
    RackEject {
        /// 盘位序号。
        bay: u8,
    },
    /// 盘位里那张盘的优先级换下一档。
    DiskPriority {
        /// 盘位序号。
        bay: u8,
    },
    /// 让盘位里那张盘只收现在装着的种类，已经指定过的就解除。
    DiskPartition {
        /// 盘位序号。
        bay: u8,
    },
    /// 指定物品巨库收哪一种，空为取消。
    BulkLock {
        /// 物品登记键。
        item: Option<String>,
    },
    /// 切换物品巨库的超量销毁。
    BulkVoid,
    /// 写一张工艺卡。`blank` 是空白卡所在的背包格，没有则从网络里扣。
    CardWrite {
        /// 要写的摆放。
        draft: Box<DraftNames>,
        /// 空白卡所在的背包格。
        blank: Option<u16>,
    },
    /// 把背包第 `slot` 格的卡放进装配台或供料口的第 `card` 个卡位。
    CardInsert {
        /// 装配台或供料口的位置。
        provider: [Coord; 3],
        /// 卡位序号。
        card: u8,
        /// 主背包格序号。
        slot: u16,
        /// 卡的内容，服务端填写。
        stack: Carried,
    },
    /// 取下一张卡。
    CardEject {
        /// 装配台或供料口的位置。
        provider: [Coord; 3],
        /// 卡位序号。
        card: u8,
    },
    /// 点机柜的一个插槽：手上的部件装得进就装，否则把插槽拆空。
    CabinetClick {
        /// 整柜自下而上的插槽序号。
        socket: u8,
        /// 手上物品所在的背包格。
        slot: Option<u16>,
        /// 手上物品的内容，服务端填写；空名表示空手。
        part: Carried,
    },
    /// 流体导出口换下一种要送的液体。
    PortFluid,
    /// 拿着一种物品右键导出口：指定它，已经指定的就取消。
    PortItem {
        /// 物品登记键。
        item: String,
    },
    /// 把背包第 `slot` 格的一张功能卡装进接口或无线接入点。
    PortCardAdd {
        /// 主背包格序号。
        slot: u16,
        /// 卡的内容，服务端填写。
        card: Carried,
    },
    /// 取出这一格里全部功能卡。
    PortCardsTake,
    /// 把这一格的设置抄到背包第 `slot` 格的记忆卡上。
    MemoryCopy {
        /// 记忆卡所在的背包格。
        slot: u16,
        /// 卡的内容，服务端填写。
        card: Carried,
    },
    /// 背包第 `slot` 格的便携流体盘和这一格储罐之间搬液体。
    DiskFluid {
        /// 盘所在的背包格。
        slot: u16,
        /// 为真时倒进储罐，否则抽进盘。
        pour: bool,
        /// 盘的内容，服务端填写。
        card: Carried,
    },
    /// 把背包第 `slot` 格记忆卡上的设置贴到这一格。
    MemoryPaste {
        /// 记忆卡所在的背包格。
        slot: u16,
        /// 卡的内容，服务端填写。
        card: Carried,
    },
}

/// 一次操作里背包的变化。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BagMove {
    /// 从第几格交出一件什么。
    pub take: Option<(u16, Carried)>,
    /// 收到些什么，每项一件。
    pub give: Vec<Carried>,
    /// 原地改写第几格物品的附加数据：旧内容和新内容。
    pub rewrite: Option<(u16, Carried, Carried)>,
}

/// 核对时要看的环境。
pub struct GearEnv<'a> {
    /// 物品表。
    pub items: &'a ItemRegistry,
    /// 合成配方。
    pub recipes: &'a RecipeRegistry,
    /// 方块世界。
    pub world: &'a dyn BlockAccess,
    /// 装配台的方块编号。
    pub assembler: Option<BlockId>,
    /// 供料口的方块编号。
    pub feed_port: Option<BlockId>,
    /// 导入口和导出口的方块编号。
    pub ports: [Option<BlockId>; 2],
    /// 无线接入点的方块编号。
    pub point: Option<BlockId>,
    /// 目标格是储罐时它现在的样子。
    pub tank: Option<crate::TankNow>,
    /// 把流体登记键换算成工厂流体编号；缺失时含流体的工艺卡写不成。
    pub fluid_id: Option<&'a FluidLookup<'a>>,
}

/// 按流体登记键查工厂流体编号。
pub type FluidLookup<'a> = dyn Fn(&str) -> Option<u32> + 'a;

fn at(p: [Coord; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl VaultNet {
    /// `pos` 处存着会随方块丢下的东西：盘架里的盘、装配台与供料口里的卡、接口和接入点里的功能卡、机柜里的部件。
    pub fn holds_items(&mut self, pos: BlockPos) -> bool {
        !self.cards_at(pos).is_empty() || self.holds_stuck_items(pos)
    }

    /// `pos` 处存着拆方块时还掉不出来的东西。功能卡不算：拆掉时一起掉出来。
    pub fn holds_stuck_items(&mut self, pos: BlockPos) -> bool {
        let racks = self.racks();
        let stored = if racks.is_bulk(pos) {
            racks.disk(pos, 0).is_some_and(|d| d.used() > 0)
        } else {
            racks.disks_in(pos) > 0
        };
        stored
            || self
                .providers
                .get(pos)
                .is_some_and(|p| p.cards.iter().any(Option::is_some))
            || self
                .cabinet(pos)
                .is_some_and(|c| c.slots.iter().any(|s| !crate::slot_items(s).is_empty()))
    }

    /// 库网方块所在的区块。服务端让它们常驻，没人走近时订单照样推进。
    pub fn chunks(&self) -> std::collections::BTreeSet<ChunkPos> {
        self.site().placed().map(|(pos, _)| pos.chunk()).collect()
    }

    /// 这个操作能否作用在 `pos` 上：盘架操作要是盘架，其余要是在线终端。
    pub fn gear_target(&mut self, pos: BlockPos, op: &GearOp) -> bool {
        match op {
            GearOp::RackInsert { .. } | GearOp::RackEject { .. } => self.is_rack(pos),
            GearOp::DiskPriority { .. } | GearOp::DiskPartition { .. } => self.is_rack(pos),
            GearOp::BulkLock { .. } | GearOp::BulkVoid => self.is_item_bulk(pos),
            GearOp::CabinetClick { .. } => self.cabinet(pos).is_some(),
            GearOp::PortFluid => self.is_port(pos),
            GearOp::PortItem { .. } => self.is_port(pos) || self.is_signal(pos),
            GearOp::PortCardAdd { .. } | GearOp::PortCardsTake => {
                self.is_port(pos) || self.is_terminal(pos)
            }
            // 是不是储罐要问工厂，`gear_bag` 里看。
            GearOp::DiskFluid { .. } => true,
            // 能不能抄贴由设置本身认。
            GearOp::MemoryCopy { .. } | GearOp::MemoryPaste { .. } => {
                self.is_port(pos) || self.is_signal(pos) || self.is_item_bulk(pos)
            }
            // 放卡取卡也能直接对着装配台或供料口做，没接网也行。
            GearOp::CardInsert { provider, .. } | GearOp::CardEject { provider, .. }
                if at(*provider) == pos && self.is_provider(pos) =>
            {
                true
            }
            _ => self.is_terminal(pos) && self.site().online(pos),
        }
    }

    /// `pos` 处是装配台或供料口。
    pub fn is_provider(&self, pos: BlockPos) -> bool {
        self.site().role_at(pos) == Some(Role::Device(DeviceKind::Feed))
    }

    fn card_at(&mut self, at: BlockPos, provider: BlockPos, card: u8) -> Option<Option<&[u8]>> {
        let own = at == provider && self.is_provider(at);
        let reached = own || self.site().peers_of(at).contains(&provider);
        if usize::from(card) >= CARD_SLOTS || !reached {
            return None;
        }
        let stored = self.providers.get(provider);
        Some(stored.and_then(|p| p.cards[usize::from(card)].as_deref()))
    }
}
