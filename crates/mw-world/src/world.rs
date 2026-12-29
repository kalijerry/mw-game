//! 世界：区块表、方块读写、变更事件和待重建网格的区块集合。

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::chunk::Chunk;
use crate::chunk_map::ChunkMap;
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_VOLUME};
use crate::light_rows::LightRows;
pub use crate::world_event::WorldEvent;
#[cfg(test)]
mod remove_tests;
mod set_block_with;

/// 只读查询。未加载区块返回 `None`，调用方自行决定如何处理。
pub trait BlockAccess {
    /// 方块编号；区块未加载时为 `None`。
    fn block(&self, pos: BlockPos) -> Option<BlockId>;

    /// 该格的光照。默认实现视为全天光、无方块光，供不带光照的世界使用。
    fn light(&self, _pos: BlockPos) -> Light {
        Light { sky: 15, block: 0 }
    }

    /// 世界里真正的方块。[`BlockAccess::block`] 为了画法改口的视图（如 [`crate::CoarseView`]）
    /// 在这里照实回答，其余实现两者相同。
    fn real_block(&self, pos: BlockPos) -> Option<BlockId> {
        self.block(pos)
    }

    /// 该格断开的连接面，第 i 位对应 `Face::ALL[i]`。见 [`World::set_cut`]。
    fn cut_faces(&self, _pos: BlockPos) -> u8 {
        0
    }

    /// 该格的含水伴生流体（不影响方块自身编号）。见 [`World::set_waterlog`]。
    fn waterlog(&self, _pos: BlockPos) -> Option<crate::fluid_def::FluidInfo> {
        None
    }

    /// 该区块的含水伴生流体表，没有含水格时返回 `None`。
    fn waterlog_chunk(&self, _pos: ChunkPos) -> Option<&crate::waterlog::ChunkWaterlog> {
        None
    }

    /// 返回指定区块的只读引用（用于调色板剪枝与邻域批量拷贝）；未加载或不支持时返回 `None`。
    /// 覆写 [`BlockAccess::block`] 的实现必须一并覆写此方法与 [`BlockAccess::is_uniform_air`]，
    /// 避免快路径与 `block()` 语义不一致。
    fn chunk_ref(&self, _pos: ChunkPos) -> Option<&Chunk> {
        None
    }

    /// 返回指定区块的光照引用（用于邻域批量拷贝）；无光照或不支持时返回 `None`。
    /// 覆写 [`BlockAccess::light`] 的实现建议一并覆写此方法以保持快路径一致。
    fn light_ref(&self, _pos: ChunkPos) -> Option<&LightRows> {
        None
    }

    /// 该区块是否整体视作空气（粗网格接缝视图可覆写此快路径）。
    /// 能确定整块没有载入（`block()` 处处为 `None`）的实现也应答是，免得网格器逐格去问。
    /// 覆写 [`BlockAccess::block`] 的实现必须一并覆写 [`BlockAccess::chunk_ref`] 与此方法。
    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.chunk_ref(pos).is_some_and(Chunk::is_empty)
    }
}

/// 一格的光照，各 0..=15。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Light {
    /// 天光，0..=15。
    pub sky: u8,
    /// 方块光，0..=15。
    pub block: u8,
}

/// 写入用的整块光照，每格一字节：高四位天光，低四位方块光，下标同 [`crate::LocalPos::index`]。
/// 世界里按行去重存放，读出的是 [`LightRows`]。
pub type LightData = Box<[u8; CHUNK_VOLUME]>;

/// 已加载坐标集合的标记。不同世界或增删过坐标后，旧标记都不再匹配。
pub struct LoadedStamp(Arc<()>);

impl LoadedStamp {
    /// 只检查坐标集合，原地改块、替换内容和重算光照都不影响结果。
    pub fn matches(&self, world: &World) -> bool {
        world
            .loaded_stamp
            .as_ref()
            .is_some_and(|stamp| Arc::ptr_eq(stamp, &self.0))
    }
}

/// 单个世界。同一时刻只应有一个写入者，见运行架构。
#[derive(Default)]
pub struct World {
    /// 区块用 `Arc` 存放：后台任务的快照共享同一份数据，主线程写入时才按需复制（写时复制）。
    pub(crate) chunks: ChunkMap<Arc<Chunk>>,
    // 仅在有调用方需要比对时分配一次，连续增删区块不分配。
    loaded_stamp: Option<Arc<()>>,
    pub(crate) events: Vec<WorldEvent>,
    pub(crate) dirty: BTreeSet<ChunkPos>,
    pub(crate) light: ChunkMap<Arc<LightRows>>,
    pub(crate) light_dirty: BTreeSet<ChunkPos>,
    pub(crate) light_rev: ChunkMap<u64>,
    /// 区块最近一次参与光照计算时的方块内容。与现状逐格比较可得出自那以后的编辑，
    /// 供增量光照使用；没有记录的区块（新放入、边界光照待重算）只能整体重算。
    pub(crate) lit: ChunkMap<Arc<Chunk>>,
    pub(crate) modified: BTreeSet<ChunkPos>,
    pub(crate) cuts: ChunkMap<crate::links::ChunkCuts>,
    pub(crate) waterlog: ChunkMap<crate::waterlog::ChunkWaterlog>,
    pub(crate) edit_check: Option<Box<dyn Fn(BlockPos) -> bool + Send + Sync>>,
    pub(crate) rev_counter: u64,
    /// 见 [`crate::World::set_annex`]。
    pub(crate) annex: ChunkMap<Arc<Chunk>>,
}

impl BlockAccess for World {
    fn cut_faces(&self, pos: BlockPos) -> u8 {
        crate::links::lookup(self.cuts.get(&pos.chunk()), pos)
    }

    fn waterlog(&self, pos: BlockPos) -> Option<crate::fluid_def::FluidInfo> {
        crate::waterlog::lookup(self.waterlog.get(&pos.chunk()), pos)
    }

    fn waterlog_chunk(&self, pos: ChunkPos) -> Option<&crate::waterlog::ChunkWaterlog> {
        self.waterlog.get(&pos)
    }

    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.chunk(pos.chunk()).map(|c| c.get(pos.local()))
    }

    fn light(&self, pos: BlockPos) -> Light {
        match self.light.get(&pos.chunk()) {
            Some(d) => {
                let v = d[pos.local().index()];
                Light {
                    sky: v >> 4,
                    block: v & 15,
                }
            }
            None => Light::default(),
        }
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunk(pos)
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.light.get(&pos).map(|d| &**d)
    }
}

impl World {
    /// 创建空世界。
    pub fn new() -> Self {
        Self::default()
    }

    /// 区块是否已加载。
    pub fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    /// 已加载区块（或附页，见 [`World::set_annex`]）的只读引用；都没有时为 `None`。
    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        let loaded = self.chunks.get(&pos).map(|c| &**c);
        loaded.or_else(|| self.annexed(pos))
    }

    pub(crate) fn chunk_arc(&self, pos: ChunkPos) -> Option<&Arc<Chunk>> {
        self.chunks.get(&pos)
    }

    /// 已加载区块数。
    pub fn loaded_count(&self) -> usize {
        self.chunks.len()
    }

    /// 记住这一次的已加载坐标集合，不复制坐标，也不依赖变更事件的消费时机。
    pub fn loaded_stamp(&mut self) -> LoadedStamp {
        let stamp = self.loaded_stamp.get_or_insert_with(Arc::default);
        LoadedStamp(Arc::clone(stamp))
    }

    /// 已加载区块的坐标，顺序不定。
    pub fn loaded(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.chunks.keys().copied()
    }

    /// 方块查询，未加载按空气处理。
    pub fn block_or_air(&self, pos: BlockPos) -> BlockId {
        self.block(pos).unwrap_or(AIR)
    }

    /// 为有外部状态的方块安装宿主检查。拒绝替换时两种写入口都返回 None，不发事件。
    pub fn set_edit_check(&mut self, check: impl Fn(BlockPos) -> bool + Send + Sync + 'static) {
        self.edit_check = Some(Box::new(check));
    }

    /// 宿主检查是否允许换掉这一格，只看不写。成批改动先逐格问清，免得改到一半被拒。
    pub fn may_edit(&self, pos: BlockPos) -> bool {
        self.edit_check.as_ref().is_none_or(|check| check(pos))
    }

    pub(crate) fn write_block_keeping_waterlog(
        &mut self,
        pos: BlockPos,
        id: BlockId,
        mark_light: bool,
    ) -> Option<BlockId> {
        let prev = self.chunks.get(&pos.chunk())?.get(pos.local());
        if prev != AIR && prev != id && !self.may_edit(pos) {
            return None;
        }
        if prev == id {
            self.mark_dirty_around(pos);
            if mark_light {
                self.light_dirty.insert(pos.chunk());
                self.bump_light_revision(pos.chunk());
            }
            self.modified.insert(pos.chunk());
            return Some(prev);
        }
        let chunk = self.chunks.get_mut(&pos.chunk())?;
        let old = Arc::make_mut(chunk).set(pos.local(), id);
        self.events
            .push(WorldEvent::BlockChanged { pos, old, new: id });
        self.set_cut(pos, 0);
        self.mark_dirty_around(pos);
        if mark_light {
            self.light_dirty.insert(pos.chunk());
            self.bump_light_revision(pos.chunk());
        }
        self.modified.insert(pos.chunk());
        Some(old)
    }

    fn write_block(
        &mut self,
        pos: BlockPos,
        id: BlockId,
        light_if: impl FnOnce(BlockId, BlockId) -> bool,
    ) -> Option<BlockId> {
        let prev = self.chunks.get(&pos.chunk())?.get(pos.local());
        if prev != AIR && prev != id && !self.may_edit(pos) {
            return None;
        }
        // 没有变化就不碰数据：写时复制会让本区块与光照基线各占一份。
        if prev == id {
            return Some(prev);
        }
        let chunk = self.chunks.get_mut(&pos.chunk())?;
        let old = Arc::make_mut(chunk).set(pos.local(), id);
        self.events
            .push(WorldEvent::BlockChanged { pos, old, new: id });
        self.set_cut(pos, 0);
        self.clear_waterlog_raw(pos);
        self.mark_dirty_around(pos);
        if light_if(old, id) {
            self.light_dirty.insert(pos.chunk());
            self.bump_light_revision(pos.chunk());
        }
        self.modified.insert(pos.chunk());
        Some(old)
    }

    /// 写入方块，返回旧值。区块未加载时返回 `None` 且不改动。
    /// 内容变化时发出事件，并标记本区块及贴边的相邻区块需要重建网格。
    pub fn set_block(&mut self, pos: BlockPos, id: BlockId) -> Option<BlockId> {
        self.write_block(pos, id, |_, _| true)
    }
}
