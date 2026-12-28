//! 记忆卡：把一个接口或巨库的设置抄到卡上，再贴给同一类的另一个。
//!
//! 设置存在卡自己的附加数据里，物品和液体按登记键与编号记。

use crate::{Carried, VaultNet};
use mw_items::ItemRegistry;
use mw_save::{Reader, Writer};
use mw_world::BlockPos;

/// 记忆卡的物品键。
pub const MEMORY_ITEM: &str = "vault_tool_memory";
/// 记忆卡上设置数据的项名。
pub const MEMORY_ENTRY: &str = "vault.memory";

/// 一张记忆卡上记着的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setup {
    /// 导入口或导出口：指定名单和液体。
    Port {
        /// 物品登记键。
        items: Vec<String>,
        /// 液体编号。
        fluid: Option<u32>,
    },
    /// 库存信号口：看哪种物品、满强度件数。
    Signal {
        /// 没指定时为空。
        watch: Option<(String, u32)>,
    },
    /// 物品巨库：指定的物品和超量销毁。
    Bulk {
        /// 物品登记键。
        item: Option<String>,
        /// 是否销毁超量。
        void: bool,
    },
}

impl Setup {
    /// 这类设置的中文叫法。
    pub fn name(&self) -> &'static str {
        match self {
            Self::Port { .. } => "接口",
            Self::Signal { .. } => "库存信号口",
            Self::Bulk { .. } => "物品巨库",
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match self {
            Self::Port { items, fluid } => {
                w.u8(0).u32(items.len() as u32);
                for item in items {
                    w.str(item);
                }
                w.u32(fluid.unwrap_or(u32::MAX));
            }
            Self::Signal { watch } => {
                let (item, target) = watch.as_ref().map_or(("", 0), |(i, t)| (i, *t));
                w.u8(1).str(item).u32(target);
            }
            Self::Bulk { item, void } => {
                w.u8(2).str(item.as_deref().unwrap_or(""));
                w.u8(u8::from(*void));
            }
        }
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader::new(bytes);
        let kind = r.u8().ok()?;
        let text = |r: &mut Reader<'_>| String::from_utf8(r.bytes().ok()?.to_vec()).ok();
        if kind == 0 {
            let n = r.u32().ok()?;
            let items = (0..n).map(|_| text(&mut r)).collect::<Option<Vec<_>>>()?;
            let fluid = Some(r.u32().ok()?).filter(|&f| f != u32::MAX);
            return Some(Self::Port { items, fluid });
        }
        let item = Some(text(&mut r)?).filter(|s| !s.is_empty());
        Some(match kind {
            1 => {
                let target = r.u32().ok()?;
                Self::Signal {
                    watch: item.map(|i| (i, target)),
                }
            }
            2 => Self::Bulk {
                item,
                void: r.u8().ok()? != 0,
            },
            _ => return None,
        })
    }

    /// 卡上记着的设置；不是记忆卡或还没抄过时为 `None`。
    pub fn of(card: &Carried) -> Option<Self> {
        let entry = card.data.iter().find(|(k, _)| k == MEMORY_ENTRY)?;
        Self::decode(&entry.1).filter(|_| card.item == MEMORY_ITEM)
    }

    /// 把设置写到卡上后的样子。
    pub fn on(&self, card: &Carried) -> Carried {
        let mut out = card.clone();
        out.data.retain(|(k, _)| k != MEMORY_ENTRY);
        out.data.push((MEMORY_ENTRY.into(), self.encode()));
        out.data.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

impl VaultNet {
    /// `pos` 处可以抄走的设置；这一格没有可设置的东西时为 `None`。
    pub fn setup_at(&mut self, pos: BlockPos, items: &ItemRegistry) -> Option<Setup> {
        let key = |id| items.get(id).key.clone();
        if self.is_signal(pos) {
            let watch = self.signal_watch(pos).map(|w| (key(w.0), w.1));
            return Some(Setup::Signal { watch });
        }
        if self.is_port(pos) {
            let items = self.port_items(pos).iter().map(|&id| key(id)).collect();
            return Some(Setup::Port {
                items,
                fluid: self.port_fluid(pos),
            });
        }
        if self.is_item_bulk(pos) {
            let view = self.bulk_view(pos)?;
            return Some(Setup::Bulk {
                item: view.locked.map(|k| key(mw_items::ItemId(k))),
                void: view.void_overflow,
            });
        }
        None
    }

    /// `setup` 能不能贴到 `pos`：种类要一致，记着的物品要还在物品表里。
    pub fn setup_fits(&mut self, pos: BlockPos, setup: &Setup, items: &ItemRegistry) -> bool {
        let mut named: Vec<&String> = Vec::new();
        match setup {
            Setup::Port { items, .. } => named.extend(items),
            Setup::Bulk { item, .. } => named.extend(item),
            Setup::Signal { watch } => named.extend(watch.as_ref().map(|w| &w.0)),
        }
        let here = self.setup_at(pos, items);
        here.is_some_and(|s| s.name() == setup.name())
            && named.into_iter().all(|i| items.id(i).is_some())
    }

    /// 把 `setup` 贴到 `pos`。贴不上返回 `false`。
    pub fn apply_setup(&mut self, pos: BlockPos, setup: &Setup, items: &ItemRegistry) -> bool {
        if !self.setup_fits(pos, setup, items) {
            return false;
        }
        match setup {
            Setup::Port { items: list, fluid } => {
                let list = list.iter().filter_map(|i| items.id(i)).collect();
                self.set_filter(pos, list, *fluid);
                true
            }
            Setup::Signal { watch } => {
                let watch = watch.as_ref();
                let watch = watch.and_then(|(i, t)| Some((items.id(i)?, *t)));
                self.put_signal(pos, watch);
                true
            }
            Setup::Bulk { item, void } => {
                let want = item.as_ref().and_then(|i| items.id(i)).map(|i| i.0);
                if !self.bulk_lock(pos, want) {
                    return false;
                }
                if self
                    .bulk_view(pos)
                    .is_some_and(|v| v.void_overflow != *void)
                {
                    self.bulk_toggle_void(pos);
                }
                true
            }
        }
    }
}
