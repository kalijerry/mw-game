//! 联机终端页之外的三种窗口内容：盘架、工艺卡编码终端和供料终端。

use crate::{disk_stack, VaultNet};
pub use cabinet::RemoteCabinet;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{Reader, Writer};
use mw_vault::media::Medium;
use mw_vault_site::SLOTS;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord};

mod cabinet;
mod wire;

/// 一份供料终端内容最多带的组数。
const MAX_GROUPS: usize = 256;
/// 一组或一张卡最多带的条目数。
const MAX_PARTS: usize = 64;
const BLANK: &str = "vault_rcard_blank";

/// 盘架里的一张盘。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteDisk {
    /// 盘的物品登记键。
    pub item: String,
    /// 已用容量，物品按件、流体按毫升。
    pub used: u64,
    /// 总容量。
    pub cap: u64,
    /// 是否流体盘。
    pub fluid: bool,
    /// 优先级。
    pub priority: i8,
    /// 指定了几种；没指定为 `None`。
    pub partition: Option<u32>,
}

/// 物品登记键与数量。
pub type Named = Vec<(String, u64)>;

/// 一张工艺卡。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCard {
    /// 输入。
    pub inputs: Named,
    /// 产物。
    pub outputs: Named,
}

/// 供料终端上的一组。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteProvider {
    /// 装配台或供料口的位置。
    pub pos: [Coord; 3],
    /// 组名用的方块名，由客户端换成显示名。
    pub block: String,
    /// 固定数量的卡位。
    pub cards: Vec<Option<RemoteCard>>,
}

/// 库存页以外的窗口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemotePage {
    /// 盘架：固定数量的盘位。
    Drive(Vec<Option<RemoteDisk>>),
    /// 编码终端：网络里空白卡的数量。
    Encoder {
        /// 不含玩家背包里的。
        blanks: u64,
    },
    /// 供料终端。
    Providers(Vec<RemoteProvider>),
    /// 装配台或供料口自己的放卡窗口。
    Provider {
        /// 这一台的卡位。
        group: RemoteProvider,
        /// 接没接上网、挨着什么。
        status: Vec<String>,
    },
    /// 只有一段说明：没接上网的终端，或只需要告诉玩家现状的接口。
    Notice(Vec<String>),
    /// 机柜。
    Cabinet(RemoteCabinet),
    /// 单品巨库控制器。
    Bulk {
        /// 叠满的储量层数。
        layers: u32,
        /// 指定的物品登记键；没指定为空。
        item: String,
        /// 现存件数。
        used: u64,
        /// 容量。
        cap: u64,
        /// 超量销毁是否开着。
        void_overflow: bool,
    },
    /// 导入口或流体导出口。
    Port {
        /// 是导入口。
        import: bool,
        /// 装着的加速卡张数。
        cards: u8,
        /// 正在送的液体登记名；没指定为空。
        fluid: String,
        /// 能指定几样。
        slots: u8,
        /// 导入口的名单是不是“列出的不收”。
        invert: bool,
        /// 指定的物品登记键。
        items: Vec<String>,
    },
    /// 库存信号口。
    Signal {
        /// 在看的物品登记键；没指定为空。
        item: String,
        /// 满强度要的件数。
        target: u32,
        /// 当前强度。
        level: u32,
    },
}

fn text(r: &mut Reader<'_>) -> Result<String, String> {
    let b = r.bytes()?;
    if b.len() > mw_items::MAX_RESOURCE_NAME {
        return Err("名称过长".into());
    }
    String::from_utf8(b.to_vec()).map_err(|e| e.to_string())
}

fn count(r: &mut Reader<'_>, max: usize) -> Result<usize, String> {
    let n = r.u32()? as usize;
    if n > max {
        return Err("库网窗口条目超限".into());
    }
    Ok(n)
}

fn put_named(w: &mut Writer, list: &Named) {
    w.u32(list.len().min(MAX_PARTS) as u32);
    for (name, n) in list.iter().take(MAX_PARTS) {
        w.bytes(name.as_bytes()).u64(*n);
    }
}

fn get_named(r: &mut Reader<'_>) -> Result<Named, String> {
    (0..count(r, MAX_PARTS)?)
        .map(|_| Ok((text(r)?, r.u64()?)))
        .collect()
}

impl VaultNet {
    /// `pos` 处的方块对应哪种窗口；库存终端和别的方块为 `None`。
    /// 编码和供料终端要在线才有内容。
    pub fn remote_page(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Option<RemotePage> {
        let block = world.block(pos).and_then(|id| blocks.def(id));
        let import = block.is_some_and(|d| d.name == crate::ports::IMPORT);
        if import || block.is_some_and(|d| d.name == crate::ports::EXPORT) {
            // 名称要工厂的液体表和物品表，由调用方填。
            return Some(RemotePage::Port {
                import,
                cards: self.port_cards(pos),
                slots: self.filter_slots(pos),
                invert: self.port_inverted(pos),
                fluid: String::new(),
                items: self
                    .port_items(pos)
                    .iter()
                    .map(|&id| items.get(id).key.clone())
                    .collect(),
            });
        }
        if block.is_some_and(|d| d.name == crate::signal_port::SIGNAL_BLOCK) {
            return Some(self.signal_page(pos, items));
        }
        if self.site().bulk_medium(pos) == Some(Medium::Item) {
            let view = self.bulk_view(pos)?;
            let item = view.locked.and_then(|k| items.resource_name(k));
            return Some(RemotePage::Bulk {
                layers: view.layers,
                item: item.unwrap_or_default(),
                used: view.used,
                cap: view.capacity,
                void_overflow: view.void_overflow,
            });
        }
        if self.is_rack(pos) {
            let disks = (0..SLOTS)
                .map(|i| {
                    let disk = self.stored().disk(pos, i)?;
                    let stack = disk_stack(items, disk)?;
                    Some(RemoteDisk {
                        item: items.get(stack.item).key.clone(),
                        used: disk.used(),
                        cap: disk.limits.total,
                        fluid: disk.medium == Medium::Fluid,
                        priority: disk.priority,
                        partition: disk.whitelist.as_ref().map(|w| w.len() as u32),
                    })
                })
                .collect();
            return Some(RemotePage::Drive(disks));
        }
        if let Some(view) = self.cabinet(pos) {
            let totals = self.cabinet_totals(pos);
            return Some(RemotePage::Cabinet(RemoteCabinet {
                slots: view.slots.iter().map(crate::slot_items).collect(),
                units: totals.units,
                order_slots: totals.slots,
                power: totals.power,
            }));
        }
        let name = &blocks.def(world.block(pos)?)?.name;
        if self.is_provider(pos) {
            let group = self.remote_provider(pos, items, world, blocks)?;
            let status = self.status_lines(pos, items, world, blocks)?;
            return Some(RemotePage::Provider { group, status });
        }
        let port = matches!(
            name.as_str(),
            "base:vault_port_in" | "base:vault_port_ext" | "base:vault_port_ext_fluid"
        );
        if port || (self.site().role_at(pos).is_some() && !self.site().online(pos)) {
            return self
                .status_lines(pos, items, world, blocks)
                .map(RemotePage::Notice);
        }
        match name.as_str() {
            "base:vault_term_card" => {
                let key = items.id(BLANK)?.0;
                let stock = self.stock(pos)?;
                let blanks = mw_vault::vault::Stock::total(&stock, Medium::Item, key);
                Some(RemotePage::Encoder { blanks })
            }
            "base:vault_term_feed" => Some(RemotePage::Providers(
                self.remote_providers(pos, items, world, blocks),
            )),
            _ => None,
        }
    }

    fn remote_providers(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Vec<RemoteProvider> {
        self.providers_view(pos, items, world, blocks, &|block| block.to_owned())
            .into_iter()
            .map(|p| remote_group(items, p))
            .collect()
    }

    fn remote_provider(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Option<RemoteProvider> {
        // 自己的窗口用本身的名字，挨着什么写在状态行里。
        let own = blocks.def(world.block(pos)?)?.name.clone();
        let view = self.provider_view(pos, items, world, blocks, &|_| own.clone())?;
        Some(remote_group(items, view))
    }
}

fn remote_group(items: &ItemRegistry, p: crate::ProviderView) -> RemoteProvider {
    let named = |list: Vec<(u32, u64)>| -> Named {
        list.into_iter()
            .filter(|(k, _)| (*k as usize) < items.len())
            .map(|(k, n)| (items.get(ItemId(k)).key.clone(), n))
            .collect()
    };
    RemoteProvider {
        pos: [p.pos.x, p.pos.y, p.pos.z],
        block: p.name,
        cards: p
            .cards
            .into_iter()
            .map(|c| {
                c.map(|c| RemoteCard {
                    inputs: named(c.inputs),
                    outputs: named(c.outputs),
                })
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
