//! 把各来源与阶段组合成世界生成器。每个阶段在 trait 之后，可单独替换。

use crate::access::{ChunkAccess, Slab};
use crate::cave_mask::ChunkCaveMask;
use crate::climate::ClimateSource;
use crate::columns::{ColumnCache, Columns};
use crate::dispatch::{SerialDispatch, WorkDispatch};
use crate::ores::DepositSource;
use crate::palette::Palette;
use crate::terrain::HeightSource;
use mw_world::{Chunk, ChunkPos, ChunkSource, AIR};

/// 阶段只读的生成环境。
pub struct GenCtx<'a> {
    pub seed: i64,
    /// 当前生成器的版本号（v1 = 1，v2 = 2）。
    pub version: u32,
    pub palette: &'a Palette,
    pub height: &'a dyn HeightSource,
    pub climate: &'a dyn ClimateSource,
    pub deposits: &'a dyn DepositSource,
    /// 单区块生成期间共享的 4 KiB 洞穴掩码槽位；独立查询上下文为 `None`。
    pub cave_mask: Option<&'a ChunkCaveMask>,
}

/// 生成阶段：只能读环境和写当前区块，必须是坐标的纯函数。
pub trait Stage: Send + Sync {
    fn name(&self) -> &'static str;
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess);
}

/// `seed`、`height` 和 `climate` 要在生成第一个区块之前定好：地表按列缓存，之后再换会混用旧值。
pub struct WorldGen {
    pub seed: i64,
    pub palette: Palette,
    pub height: Box<dyn HeightSource>,
    pub climate: Box<dyn ClimateSource>,
    pub deposits: Box<dyn DepositSource>,
    pub stages: Vec<Box<dyn Stage>>,
    /// 算过的地表，新建时取默认值即可。
    pub columns: ColumnCache,
}

impl WorldGen {
    /// 兼容默认预设：返回 `v1 / standard`（与 [`Self::standard_v1`] 相同）。
    pub fn standard(seed: i64, palette: Palette) -> Self {
        crate::v2_dispatch::build_standard_v1(seed, palette)
    }

    /// 显式构造逐格兼容的 `v1 / standard` 世界生成器。
    pub fn standard_v1(seed: i64, palette: Palette) -> Self {
        crate::v2_dispatch::build_standard_v1(seed, palette)
    }

    /// 显式构造默认接通后期洞穴与地形阶段的 `v2 / standard` 世界生成器。
    pub fn standard_v2(seed: i64, palette: Palette) -> Self {
        crate::v2_dispatch::build_standard_v2(seed, palette)
    }

    /// 当前生成器绑定的版本号。
    pub fn version(&self) -> u32 {
        self.columns.version()
    }

    pub fn ctx(&self) -> GenCtx<'_> {
        GenCtx {
            seed: self.seed,
            version: self.columns.version(),
            palette: &self.palette,
            height: &*self.height,
            climate: &*self.climate,
            deposits: &*self.deposits,
            cave_mask: None,
        }
    }

    /// 在名为 `after` 的阶段之后插入新阶段；找不到时放到最后。
    pub fn insert_after(&mut self, after: &str, stage: Box<dyn Stage>) {
        let at = self
            .stages
            .iter()
            .position(|s| s.name() == after)
            .map_or(self.stages.len(), |i| i + 1);
        self.stages.insert(at, stage);
    }

    pub fn stage_names(&self) -> Vec<&'static str> {
        self.stages.iter().map(|s| s.name()).collect()
    }

    /// 生成一个区块。
    pub fn chunk(&self, pos: ChunkPos) -> Chunk {
        let mut slab = Slab::new(pos, AIR);
        let (height, climate) = (&*self.height, &*self.climate);
        let columns = Columns::new(self.seed, height, climate, &self.columns, pos);
        let cave_mask = ChunkCaveMask::new(slab.origin());
        let ctx = GenCtx {
            height: &columns,
            climate: &columns,
            cave_mask: Some(&cave_mask),
            ..self.ctx()
        };
        for s in &self.stages {
            s.apply(&ctx, &mut slab);
        }
        slab.chunk
    }

    /// 通过宿主派发器生成一批区块，结果与输入顺序一一对应。
    pub fn chunks_with(&self, list: &[ChunkPos], dispatch: &impl WorkDispatch) -> Vec<Chunk> {
        let mut slots: Vec<(ChunkPos, Option<Chunk>)> =
            list.iter().copied().map(|p| (p, None)).collect();
        dispatch.for_each(&mut slots, |(pos, out)| {
            *out = Some(self.chunk(*pos));
        });
        slots
            .into_iter()
            .map(|(_, c)| c.expect("每个位置都已生成"))
            .collect()
    }

    /// 兼容入口：串行生成一批区块（`_threads` 已忽略，并行请用 [`Self::chunks_with`]）。
    pub fn chunks(&self, list: &[ChunkPos], _threads: usize) -> Vec<Chunk> {
        self.chunks_with(list, &SerialDispatch)
    }
}

impl ChunkSource for WorldGen {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        self.chunk(pos)
    }
}
