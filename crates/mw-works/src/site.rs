//! 世界里的统筹台、厂务口、打包器和拆包器：摆放、开关和按游戏时间推进。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};

use crate::desk::Desk;
use crate::feed::Held;
use crate::order::{Kind, MAX_ORDERS, QTYS};
use crate::{Floor, Item};

/// 频道号从 0 到这里减一。
pub const CHANNELS: u8 = 16;
/// 统筹台每秒用多少电。
pub const DESK_POWER: u64 = 240;
/// 打包器每秒用多少电。
pub const PACKER_POWER: u64 = 900;
/// 拆包器每秒用多少电。
pub const UNPACKER_POWER: u64 = 300;
/// 窗口一页列几种候选货。
pub(crate) const PAGE: usize = 6;

/// 四种方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Block {
    /// 统筹台。
    Desk,
    /// 厂务口。
    Gate,
    /// 打包器：把货装进胶囊发走。
    Packer,
    /// 拆包器：收胶囊。
    Unpacker,
}

impl Block {
    /// 各种方块的物品键。
    pub const ALL: [(Block, &'static str); 4] = [
        (Block::Desk, "works_desk"),
        (Block::Gate, "works_gate"),
        (Block::Packer, "bulk_packer"),
        (Block::Unpacker, "bulk_unpacker"),
    ];

    /// 每秒用多少电；厂务口不用电。
    pub fn power(self) -> u64 {
        match self {
            Block::Desk => DESK_POWER,
            Block::Gate => 0,
            Block::Packer => PACKER_POWER,
            Block::Unpacker => UNPACKER_POWER,
        }
    }
}

/// 一张统筹台管得着的厂房。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Net {
    /// 统筹台。
    pub desk: BlockPos,
    /// 同一张库网里、装了厂务口的厂房。
    pub floors: Vec<Floor>,
    /// 算好了排产：重新拆单更勤、送料更足、备货翻倍。
    pub scheduled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub block: Block,
    /// 打包器和拆包器的频道。
    pub channel: u8,
    pub powered: bool,
}

/// 一个世界里的全部统筹设备。
#[derive(Clone, Debug, Default)]
pub struct Works {
    pub(crate) blocks: BTreeMap<BlockId, Block>,
    pub(crate) placed: BTreeMap<BlockPos, Placed>,
    pub(crate) desks: BTreeMap<BlockPos, Desk>,
    /// 别的维度要各张网供的货，按打包器记。
    pub(crate) asks: BTreeMap<BlockPos, BTreeMap<Item, u64>>,
    /// 厂务口手上的料。
    pub(crate) held: Held,
    /// 拆掉的厂务口手上的料，等宿主取走。
    pub(crate) spilled: Vec<(BlockPos, BTreeMap<Item, u64>)>,
    pub(crate) carry_ms: u64,
    /// 同一张网里已经有别的统筹台在管的那些。
    pub(crate) spare: BTreeSet<BlockPos>,
}

impl Works {
    /// 按方块表认出四种方块，表里没有的就认不出。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        let mut blocks = BTreeMap::new();
        for (block, key) in Block::ALL {
            let Some(first) = registry.lookup(&format!("base:{key}")) else {
                continue;
            };
            let turns = registry.state(first).map_or(1, |s| s.kind.variants());
            for i in 0..u32::from(turns) {
                blocks.insert(BlockId(first.0 + i), block);
            }
        }
        Self {
            blocks,
            ..Self::default()
        }
    }

    /// 喂世界变化。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => self.put(pos, new),
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    let known = self.placed.keys().filter(|p| p.chunk() == c);
                    for pos in known.copied().collect::<Vec<_>>() {
                        if let Some(id) = world.block(pos) {
                            self.put(pos, id);
                        }
                    }
                    if !chunk.present().any(|id| self.blocks.contains_key(&id)) {
                        continue;
                    }
                    let origin = c.origin();
                    for (p, id) in chunk.iter() {
                        if self.blocks.contains_key(&id) {
                            self.put(origin.offset([p.x, p.y, p.z].map(i32::from)), id);
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    fn put(&mut self, pos: BlockPos, id: BlockId) {
        let block = self.blocks.get(&id).copied();
        if self.placed.get(&pos).map(|p| p.block) == block {
            return;
        }
        self.placed.remove(&pos);
        self.desks.remove(&pos);
        self.asks.remove(&pos);
        self.spilled
            .extend(self.held.remove(&pos).map(|h| (pos, h)));
        let Some(block) = block else {
            return;
        };
        let fresh = Placed {
            block,
            channel: 0,
            powered: false,
        };
        self.placed.insert(pos, fresh);
        if block == Block::Desk {
            self.desks.insert(pos, Desk::default());
        }
    }

    /// `pos` 处是哪种方块。
    pub fn block(&self, pos: BlockPos) -> Option<Block> {
        self.placed.get(&pos).map(|p| p.block)
    }

    /// 某种方块的全部位置。
    pub fn all(&self, block: Block) -> impl Iterator<Item = BlockPos> + '_ {
        let placed = self.placed.iter();
        placed
            .filter(move |(_, p)| p.block == block)
            .map(|(&pos, _)| pos)
    }

    /// 打包器或拆包器的频道，没通电为 `None`。
    pub fn channel(&self, pos: BlockPos) -> Option<u8> {
        let placed = self.placed.get(&pos)?;
        let depot = matches!(placed.block, Block::Packer | Block::Unpacker);
        (depot && placed.powered).then_some(placed.channel)
    }

    /// 要用电的位置和每秒多少。
    pub fn demands(&self) -> Vec<(BlockPos, u64)> {
        let placed = self.placed.iter();
        placed
            .map(|(&pos, p)| (pos, p.block.power()))
            .filter(|d| d.1 > 0)
            .collect()
    }

    /// 告诉某台设备这一段电够不够。
    pub fn set_power(&mut self, pos: BlockPos, on: bool) {
        if let Some(p) = self.placed.get_mut(&pos) {
            p.powered = on;
        }
    }

    /// 换掉别的维度要各张网供的货；键是打包器的位置。
    pub fn set_asks(&mut self, asks: BTreeMap<BlockPos, BTreeMap<Item, u64>>) {
        self.asks = asks;
    }

    /// 告诉统筹台：别处送来的货进了它的库网。
    pub fn landed(&mut self, desk: BlockPos, goods: &BTreeMap<Item, u64>) {
        if let Some(desk) = self.desks.get_mut(&desk) {
            desk.landed(goods);
        }
    }

    /// `desk` 正在做的总单还缺哪些没厂会做、工艺卡也补不了的料。
    pub fn shorts(&self, desk: BlockPos) -> impl Iterator<Item = (Item, u64)> + '_ {
        let desk = self.desks.get(&desk).into_iter();
        desk.flat_map(|d| d.short.iter().map(|(&i, &n)| (i, n)))
    }

    /// 下一张总单要 `item`；排满了、或那里不是统筹台时返回 `false`。
    pub fn place(&mut self, desk: BlockPos, item: Item) -> bool {
        self.desks.get_mut(&desk).is_some_and(|d| d.place(item))
    }

    /// `desk` 处还能不能再排一张玩家的总单。
    pub fn can_place(&self, desk: BlockPos) -> bool {
        let own = |d: &Desk| d.orders.iter().filter(|o| o.kind == Kind::Own).count();
        self.desks.get(&desk).is_some_and(|d| own(d) < MAX_ORDERS)
    }

    /// `desk` 处有没有总单可撤。
    pub fn can_cancel(&self, desk: BlockPos) -> bool {
        let desk = self.desks.get(&desk);
        desk.is_some_and(|d| !d.orders.is_empty())
    }

    /// 撤掉正在做的总单。
    pub fn cancel(&mut self, desk: BlockPos) -> bool {
        self.desks.get_mut(&desk).is_some_and(Desk::cancel)
    }

    /// 换下一档件数。
    pub fn next_qty(&mut self, desk: BlockPos) -> bool {
        let desk = self.desks.get_mut(&desk);
        desk.map(|d| d.qty = (d.qty + 1) % QTYS.len() as u8)
            .is_some()
    }

    /// 翻到下一页候选货。
    pub fn next_page(&mut self, desk: BlockPos) -> bool {
        let desk = self.desks.get_mut(&desk);
        desk.map(|d| d.page = d.page.wrapping_add(1)).is_some()
    }

    /// 开关备货。
    pub fn toggle_reserve(&mut self, desk: BlockPos) -> bool {
        let desk = self.desks.get_mut(&desk);
        desk.map(|d| d.no_reserve = !d.no_reserve).is_some()
    }

    /// 打包器或拆包器换下一个频道。
    pub fn next_channel(&mut self, pos: BlockPos) -> bool {
        let depot = self.placed.get_mut(&pos);
        let depot = depot.filter(|p| matches!(p.block, Block::Packer | Block::Unpacker));
        depot
            .map(|p| p.channel = (p.channel + 1) % CHANNELS)
            .is_some()
    }
}
