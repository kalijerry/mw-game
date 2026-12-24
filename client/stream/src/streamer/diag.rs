//! 客户端流式加载侧的区块阶段追踪：区分生成、已收到、等光照、等网格、等上传和已显示。
//!
//! 本包不依赖 `mw-optrace`；默认关闭，关闭时每次打点仅一次 bool 判断，
//! 开启后容量固定（[`MAX_DIAG_CHUNKS`]），不随运行时间增长。

use super::ChunkStreamer;
use mw_coord::Coord;
use mw_world::ChunkPos;
use std::collections::HashMap;
use std::time::Instant;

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

struct Entry {
    stage: StreamChunkStage,
    first_at: Instant,
    entered_at: Instant,
    steps_us: [Option<u64>; StreamChunkStage::COUNT],
    seq: u64,
}

impl Entry {
    fn new(stage: StreamChunkStage, now: Instant, seq: u64) -> Self {
        Self {
            stage,
            first_at: now,
            entered_at: now,
            steps_us: [None; StreamChunkStage::COUNT],
            seq,
        }
    }

    fn move_to(&mut self, stage: StreamChunkStage, now: Instant, seq: u64) {
        if self.stage != stage {
            let spent = now.saturating_duration_since(self.entered_at).as_micros() as u64;
            let slot = &mut self.steps_us[self.stage.index()];
            *slot = Some(slot.unwrap_or(0).saturating_add(spent));
            self.stage = stage;
            self.entered_at = now;
        }
        self.seq = seq;
    }
}

#[derive(Default)]
pub(super) struct ChunkTracker {
    enabled: bool,
    seq: u64,
    entries: HashMap<ChunkPos, Entry>,
}

impl ChunkTracker {
    pub(super) fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        if !on {
            self.entries.clear();
            self.seq = 0;
        }
    }

    #[inline]
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    #[inline]
    pub(super) fn mark(&mut self, pos: ChunkPos, stage: StreamChunkStage) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        self.seq = self.seq.wrapping_add(1);
        let seq = self.seq;
        if let Some(entry) = self.entries.get_mut(&pos) {
            entry.move_to(stage, now, seq);
            return;
        }
        if self.entries.len() >= MAX_DIAG_CHUNKS {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| (e.stage != StreamChunkStage::Shown, e.seq))
                .map(|(&p, _)| p)
            {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(pos, Entry::new(stage, now, seq));
    }

    #[inline]
    pub(super) fn remove(&mut self, pos: ChunkPos) {
        if !self.enabled {
            return;
        }
        self.entries.remove(&pos);
    }

    pub(super) fn info(&self, pos: ChunkPos, now: Instant) -> ChunkStageInfo {
        let Some(e) = self.entries.get(&pos) else {
            return ChunkStageInfo::unrequested(pos);
        };
        let stuck_us = now.saturating_duration_since(e.entered_at).as_micros() as u64;
        let total_us = now.saturating_duration_since(e.first_at).as_micros() as u64;
        let mut steps_us = e.steps_us;
        steps_us[e.stage.index()] = Some(
            steps_us[e.stage.index()]
                .unwrap_or(0)
                .saturating_add(stuck_us),
        );
        ChunkStageInfo {
            pos,
            stage: e.stage,
            stuck_us,
            total_us,
            steps_us,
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

    /// 渲染器完成网格上传后调用，把对应区块从 `WaitUpload` 推进到 `Shown`。
    pub fn mark_uploaded(&mut self, keys: &[[Coord; 3]]) {
        if !self.diag.enabled() {
            return;
        }
        for key in keys {
            self.diag.mark(
                ChunkPos::new(key[0], key[1], key[2]),
                StreamChunkStage::Shown,
            );
        }
    }

    /// 查询单个区块此刻在流式加载里的阶段；若追踪未开，按现有集合即时推导（无计时）。
    pub fn chunk_stage_at(&self, pos: ChunkPos) -> ChunkStageInfo {
        if self.diag.enabled() {
            return self.diag.info(pos, Instant::now());
        }
        let stage =
            if self.live.contains(&pos) || self.world.chunk(pos).is_some_and(|c| c.is_empty()) {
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
        let now = Instant::now();
        let mut out = Vec::new();
        for dy in -radius_v..=radius_v {
            for dz in -radius_h..=radius_h {
                for dx in -radius_h..=radius_h {
                    let pos = center.offset([dx, dy, dz]);
                    let info = if self.diag.enabled() {
                        self.diag.info(pos, now)
                    } else {
                        self.chunk_stage_at(pos)
                    };
                    if info.stage != StreamChunkStage::Unrequested {
                        out.push(info);
                    }
                }
            }
        }
        out
    }
}
