//! 客户端流式加载侧的区块阶段追踪：区分生成、已收到、等光照、等网格、等上传和已显示。
//!
//! 本包不依赖 `mw-optrace`；默认关闭，关闭时每次打点仅一次 bool 判断，
//! 开启后容量固定（[`MAX_DIAG_CHUNKS`]），不随运行时间增长。

mod tracker;

use super::ChunkStreamer;
use mw_coord::Coord;
use mw_world::{Chunk, ChunkPos};
use std::time::Instant;
pub(super) use tracker::ChunkTracker;

/// 最多同时追踪的区块数量。
pub const MAX_DIAG_CHUNKS: usize = 4096;

/// 客户端流式加载能观察到的区块阶段。
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StreamChunkStage {
    #[default]
    Unrequested = 0,
    Requested = 1,
    Generating = 2,
    Received = 3,
    WaitLight = 4,
    WaitMesh = 5,
    WaitUpload = 6,
    Shown = 7,
}

impl StreamChunkStage {
    pub const COUNT: usize = 8;

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Unrequested => "unrequested",
            Self::Requested => "requested",
            Self::Generating => "generating",
            Self::Received => "received",
            Self::WaitLight => "wait_light",
            Self::WaitMesh => "wait_mesh",
            Self::WaitUpload => "wait_upload",
            Self::Shown => "shown",
        }
    }
}

/// 流式加载诊断阶段变化事件，供上层按帧批量同步到会话诊断表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamDiagEvent {
    /// 区块推进到指定阶段。
    Stage(ChunkPos, StreamChunkStage),
    /// 区块已卸载或撤销，移出追踪。内部计时缓存的淘汰不影响上层。
    Removed(ChunkPos),
}

/// 单个区块在流式加载里的状态和各阶段耗时（微秒）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkStageInfo {
    pub pos: ChunkPos,
    pub stage: StreamChunkStage,
    pub stuck_us: u64,
    pub total_us: u64,
    pub steps_us: [Option<u64>; StreamChunkStage::COUNT],
}

impl ChunkStageInfo {
    pub fn unrequested(pos: ChunkPos) -> Self {
        Self {
            pos,
            stage: StreamChunkStage::Unrequested,
            stuck_us: 0,
            total_us: 0,
            steps_us: [None; StreamChunkStage::COUNT],
        }
    }
}

impl ChunkStreamer {
    /// 开关流式加载侧的区块阶段追踪（默认关闭）。
    pub fn set_diag_enabled(&mut self, on: bool) {
        self.diag.set_enabled(on);
    }

    /// 是否已开启区块阶段追踪。
    pub fn diag_enabled(&self) -> bool {
        self.diag.enabled()
    }

    /// 取走自上次以来累积的阶段变化事件，供上层批量同步至会话诊断表。
    pub fn drain_diag_events(&mut self) -> Vec<StreamDiagEvent> {
        self.diag.drain_events()
    }

    /// 插入远端权威区块，空区块或已上屏时标 `Shown`，其余推进至 `WaitLight`。
    pub fn insert_remote(&mut self, pos: ChunkPos, chunk: Chunk) {
        let empty = chunk.is_empty();
        self.latest.remove(&pos);
        self.uploads.remove(pos);
        self.world.insert_chunk(pos, chunk);
        if empty || self.draws(pos) {
            self.diag.mark(pos, StreamChunkStage::Shown);
        } else {
            self.diag.mark(pos, StreamChunkStage::WaitLight);
        }
    }

    /// 内容与本地一致的权威快照无需重建，也不会再收到网格任务的完成事件。
    pub fn confirm_remote(&mut self, pos: ChunkPos) {
        if !self.diag.enabled() || self.diag.repeat_installed(pos) {
            return;
        }
        // 计时记录被淘汰或中途开启诊断。全遮挡的区块也可能已经建完，但没有可画的面。
        let stage = if self.waiting_to_upload(pos) {
            StreamChunkStage::WaitUpload
        } else if self.draws(pos) || self.is_chunk_meshed(pos) {
            StreamChunkStage::Shown
        } else if self.waiting_light.contains(&pos) || self.lighting.contains_key(&pos) {
            StreamChunkStage::WaitLight
        } else {
            StreamChunkStage::WaitMesh
        };
        self.diag.mark(pos, stage);
    }

    /// 明确标记一个已上屏或无需重绘的区块为 `Shown`。
    pub fn mark_diag_shown(&mut self, pos: ChunkPos) {
        if !self.waiting_to_upload(pos) {
            self.diag.mark(pos, StreamChunkStage::Shown);
        }
    }

    /// 渲染器完成网格上传后调用，把对应区块从 `WaitUpload` 推进到 `Shown`。
    pub fn mark_uploaded(&mut self, keys: &[[Coord; 3]]) {
        if !self.diag.enabled() {
            return;
        }
        for key in keys {
            let pos = ChunkPos::new(key[0], key[1], key[2]);
            if self.live.contains(&pos) && !self.waiting_to_upload(pos) {
                self.diag.mark(pos, StreamChunkStage::Shown);
            }
        }
    }

    /// 查询单个区块此刻在流式加载里的阶段；若追踪未开，按现有集合即时推导（无计时）。
    pub fn chunk_stage_at(&self, pos: ChunkPos) -> ChunkStageInfo {
        if self.diag.enabled() {
            let info = self.diag.info(pos, Instant::now());
            if info.stage != StreamChunkStage::Unrequested {
                return info;
            }
        }
        let stage = if self.waiting_to_upload(pos) {
            StreamChunkStage::WaitUpload
        } else if self.live.contains(&pos) || self.world.chunk(pos).is_some_and(|c| c.is_empty()) {
            StreamChunkStage::Shown
        } else if self.wanting_mesh.contains(&pos) {
            StreamChunkStage::WaitMesh
        } else if self.waiting_light.contains(&pos) || self.lighting.contains_key(&pos) {
            StreamChunkStage::WaitLight
        } else if self.world.is_loaded(pos) {
            StreamChunkStage::Received
        } else if self.generating.contains(&pos) {
            if self.source.deferred() {
                StreamChunkStage::Requested
            } else {
                StreamChunkStage::Generating
            }
        } else {
            StreamChunkStage::Unrequested
        };
        ChunkStageInfo {
            pos,
            stage,
            stuck_us: 0,
            total_us: 0,
            steps_us: [None; StreamChunkStage::COUNT],
        }
    }

    /// 导出以 `center` 为中心、`radius_h × radius_v` 范围内的区块阶段。
    pub fn chunk_pipeline(
        &self,
        center: ChunkPos,
        radius_h: i32,
        radius_v: i32,
    ) -> Vec<ChunkStageInfo> {
        let mut out = Vec::new();
        for dy in -radius_v..=radius_v {
            for dz in -radius_h..=radius_h {
                for dx in -radius_h..=radius_h {
                    let pos = center.offset([dx, dy, dz]);
                    let info = self.chunk_stage_at(pos);
                    if info.stage != StreamChunkStage::Unrequested {
                        out.push(info);
                    }
                }
            }
        }
        out
    }
}
