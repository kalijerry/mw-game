//! 世界里的统筹台、厂务口、打包器和拆包器：摆放、开关和按游戏时间推进。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};

use crate::desk::Desk;
use crate::order::{Io, QTYS};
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

    /// `desk` 正在做的总单还缺哪些没厂会做的料。
    pub fn shorts(&self, desk: BlockPos) -> impl Iterator<Item = (Item, u64)> + '_ {
        let desk = self.desks.get(&desk).into_iter();
        desk.flat_map(|d| d.short.iter().map(|(&i, &n)| (i, n)))
    }

    /// 过 `ms` 毫秒；凑满一秒返回真，宿主接着用 [`Works::tick`] 走这一秒。
    pub fn due(&mut self, ms: u64) -> bool {
        self.carry_ms += ms;
        if self.carry_ms < 1_000 {
            return false;
        }
        self.carry_ms %= 1_000;
        !self.desks.is_empty()
    }

    /// 走一秒。`nets` 里每张库网只列一张管事的统筹台；`feeds` 说每台打包器归哪张统筹台。
    /// 没通电的台子停下，份额留着。
    pub fn tick(&mut self, nets: &[Net], feeds: &BTreeMap<BlockPos, BlockPos>, io: &mut dyn Io) {
        let lead: BTreeSet<BlockPos> = nets.iter().map(|n| n.desk).collect();
        self.spare = self.desks.keys().copied().collect();
        self.spare.retain(|d| !lead.contains(d));
        for net in nets {
            if !self.placed.get(&net.desk).is_some_and(|p| p.powered) {
                continue;
            }
            let mut asks: BTreeMap<Item, u64> = BTreeMap::new();
            let mine = feeds.iter().filter(|(_, d)| **d == net.desk);
            for wants in mine.filter_map(|(packer, _)| self.asks.get(packer)) {
                for (&item, &n) in wants {
                    *asks.entry(item).or_default() += n;
                }
            }
            if let Some(desk) = self.desks.get_mut(&net.desk) {
                desk.tick(net, &asks, io);
            }
        }
    }

    /// 取走上次以来做完的玩家总单数和补产次数，给任务书记账。
    pub fn take_milestones(&mut self) -> (u32, u32) {
        let mut out = (0, 0);
        for desk in self.desks.values_mut() {
            out.0 += std::mem::take(&mut desk.finished);
            out.1 += std::mem::take(&mut desk.boosts);
        }
        out
    }

    /// 下一张总单要 `item`；排满了、或那里不是统筹台时返回 `false`。
    pub fn place(&mut self, desk: BlockPos, item: Item) -> bool {
        self.desks.get_mut(&desk).is_some_and(|d| d.place(item))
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
