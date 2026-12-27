//! 跨维度供料在一个维度的库网里能做的事：打包器和拆包器现在怎样、按服务端的一步收发货。
//!
//! 胶囊在路上的账归服务端，这里只记两件：打包器替别的维度惦记着什么，和刚送到、还没告诉统筹台的货。

use std::collections::BTreeMap;

use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{Reader, Writer};
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_works::{Block, Item};
use mw_world::BlockPos;

use crate::VaultNet;

mod save;

const DOMAIN: &str = "vault-supply";
const VERSION: u32 = 1;
const MAX_ROWS: u32 = 4096;

/// 按登记键列的货。
type Named = Vec<(String, u64)>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Supply {
    /// 各打包器：别的维度还等着什么。
    pub asks: BTreeMap<BlockPos, BTreeMap<Item, u64>>,
    /// 刚送到的货。
    pub landed: Vec<(BlockPos, BTreeMap<Item, u64>)>,
}

/// 服务端对一台打包器或拆包器做的一步，要么全做成，要么什么都不改。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SupplyOp {
    /// 从库网取走的，物品登记键与件数。
    pub take: Named,
    /// 放进库网的。
    pub give: Named,
    /// 换掉打包器惦记的清单；`None` 不动。
    pub asks: Option<Named>,
}

/// 一台接着库网、通着电的打包器或拆包器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Depot {
    /// 位置。
    pub pos: BlockPos,
    /// 是不是打包器。
    pub packer: bool,
    /// 频道。
    pub channel: u8,
    /// 同一张库网的代号：同一维度里代号相同就在同一张网。
    pub net: BlockPos,
    /// 打包器：量子机算好了这个维度的航线。
    pub routed: bool,
    /// 拆包器：这张网现在缺什么、缺多少。
    pub wants: Named,
}

impl SupplyOp {
    pub(crate) fn write(&self, w: &mut Writer) {
        write_named(w, &self.take);
        write_named(w, &self.give);
        w.u8(u8::from(self.asks.is_some()));
        if let Some(asks) = &self.asks {
            write_named(w, asks);
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Self {
            take: read_named(r)?,
            give: read_named(r)?,
            asks: match r.u8()? {
                0 => None,
                1 => Some(read_named(r)?),
                _ => return Err("供料清单标记不对".into()),
            },
        })
    }
}

fn write_named(w: &mut Writer, goods: &Named) {
    w.u32(goods.len() as u32);
    for (item, n) in goods {
        w.str(item).u64(*n);
    }
}

fn read_named(r: &mut Reader<'_>) -> Result<Named, String> {
    let rows = r.u32()?;
    if rows > MAX_ROWS {
        return Err("供料清单太长".into());
    }
    (0..rows)
        .map(|_| Ok((r.str()?.to_owned(), r.u64()?)))
        .collect()
}

/// 换成编号；有认不出的物品时为 `None`。
fn known(goods: &Named, items: &ItemRegistry) -> Option<BTreeMap<Item, u64>> {
    let mut out = BTreeMap::new();
    for (name, n) in goods {
        *out.entry(items.id(name)?.0).or_default() += n;
    }
    Some(out)
}

fn named<'a>(goods: impl Iterator<Item = (Item, u64)> + 'a, items: &ItemRegistry) -> Named {
    let name = |i: Item| items.get(ItemId(i)).key.clone();
    goods.map(|(i, n)| (name(i), n)).collect()
}

impl VaultNet {
    pub(crate) fn is_depot(&self, at: BlockPos) -> bool {
        self.site().online(at) && self.site().net_of(at).is_some()
    }

    /// 接着库网、通着电的全部打包器和拆包器，按位置排。
    pub fn depots(&mut self, factory: &mut FactoryState, items: &ItemRegistry) -> Vec<Depot> {
        let works = factory.works_mut();
        let mut found: Vec<(BlockPos, bool, u8)> = Vec::new();
        for (block, packer) in [(Block::Packer, true), (Block::Unpacker, false)] {
            let live = works.all(block);
            found.extend(live.filter_map(|p| Some((p, packer, works.channel(p)?))));
        }
        if found.is_empty() {
            return Vec::new();
        }
        found.retain(|f| self.is_depot(f.0));
        found.sort();
        let routed = factory.routed();
        let leads = self.lead_desks(factory);
        let mut nets: Vec<BlockPos> = Vec::new();
        let mut out = Vec::new();
        for (pos, packer, channel) in found {
            let net = nets.iter().copied().find(|&n| self.same_net(n, pos));
            let net = net.unwrap_or_else(|| {
                nets.push(pos);
                pos
            });
            let desk = leads.iter().copied().find(|&d| self.same_net(d, pos));
            let wants = match packer {
                true => Vec::new(),
                false => named(self.lacks(pos, desk, factory).into_iter(), items),
            };
            out.push(Depot {
                pos,
                packer,
                channel,
                net,
                routed: packer && routed,
                wants,
            });
        }
        out
    }

    /// `at` 这张网缺的：统筹台没处做的料，加上工艺卡补不齐的常备。
    fn lacks(
        &mut self,
        at: BlockPos,
        desk: Option<BlockPos>,
        factory: &mut FactoryState,
    ) -> BTreeMap<Item, u64> {
        let mut out: BTreeMap<Item, u64> = match desk {
            Some(desk) => factory.works_mut().shorts(desk).collect(),
            None => BTreeMap::new(),
        };
        for (landed, goods) in &self.supply.landed {
            if self.same_net(*landed, at) {
                for (item, n) in goods {
                    if let Some(lack) = out.get_mut(item) {
                        *lack = lack.saturating_sub(*n);
                    }
                }
            }
        }
        let keeps: Vec<_> = self.keeps_at(at).filter(|k| k.2).collect();
        for (item, target, _) in keeps {
            let lack = target.saturating_sub(self.held(at, item));
            *out.entry(item).or_default() += lack;
        }
        out.retain(|_, n| *n > 0);
        out
    }

    fn held(&mut self, at: BlockPos, item: Item) -> u64 {
        let stock = self.network.stock(at);
        stock.map_or(0, |s| s.total(Medium::Item, item))
    }

    /// 打包器 `at` 能往外发几件 `item`：库里的减去这张网自己要常备的。
    pub fn spare(&mut self, at: BlockPos, item: &str, items: &ItemRegistry) -> u64 {
        let Some(item) = items.id(item).map(|i| i.0) else {
            return 0;
        };
        self.held(at, item).saturating_sub(self.kept(at, item))
    }

    /// `at` 这张网自己要常备几件 `item`。
    fn kept(&self, at: BlockPos, item: Item) -> u64 {
        let kept = self.keeps_at(at).filter(|k| k.0 == item);
        kept.map(|k| k.1).max().unwrap_or(0)
    }

    /// 打包器 `at` 惦记的清单和 `asks` 是不是一样。
    pub fn asks_match(&self, at: BlockPos, asks: &Named, items: &ItemRegistry) -> bool {
        let now = self.supply.asks.get(&at).cloned().unwrap_or_default();
        self.asked(at, asks, items) == Some(now)
    }

    /// 要备到几件才发得出去：别人要的，加上自己常备的。
    fn asked(
        &self,
        at: BlockPos,
        asks: &Named,
        items: &ItemRegistry,
    ) -> Option<BTreeMap<Item, u64>> {
        let mut asks = known(asks, items)?;
        for (&item, n) in &mut asks {
            *n += self.kept(at, item);
        }
        Some(asks)
    }

    pub(crate) fn supply_apply(
        &mut self,
        at: BlockPos,
        op: &SupplyOp,
        items: &ItemRegistry,
    ) -> bool {
        let (Some(take), Some(give)) = (known(&op.take, items), known(&op.give, items)) else {
            return false;
        };
        let asks = op.asks.as_ref().map(|a| self.asked(at, a, items));
        if asks == Some(None) || !take.is_empty() && !self.draw_all(at, &take) {
            return false;
        }
        for (i, (&item, &n)) in give.iter().enumerate() {
            let put = self.network.put(at, Medium::Item, item, n);
            let put = put.and_then(Result::ok).unwrap_or(0);
            if put == n {
                continue;
            }
            // 放不下就全部退回原样。
            let undo = give.iter().take(i).map(|(&i, &n)| (i, n));
            for (item, n) in undo.chain([(item, put)]) {
                self.network.take(at, Medium::Item, item, n, n);
            }
            for (&item, &n) in &take {
                self.network.put(at, Medium::Item, item, n);
            }
            return false;
        }
        match asks.flatten() {
            Some(asks) if asks.is_empty() => {
                self.supply.asks.remove(&at);
            }
            Some(asks) => {
                self.supply.asks.insert(at, asks);
            }
            None => {}
        }
        if !give.is_empty() {
            self.supply.landed.push((at, give));
        }
        true
    }
}
