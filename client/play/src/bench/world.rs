//! 基准量的那套宿主。客户端玩法层不依赖服务端，所以怎么建世界、怎么开由上层给。

use crate::game::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos};
use std::path::Path;

/// 建世界、开世界。
pub trait BenchHost {
    /// 在空目录 `dir` 按种子建一个世界。
    fn create(&self, dir: &Path, seed: i64) -> Result<(), String>;
    /// 打开 `dir` 里的世界。
    fn open(&self, dir: &Path, view: StreamConfig) -> Result<Box<dyn BenchWorld>, String>;
}

/// 一个开着的世界。
pub trait BenchWorld {
    /// 画面这边的游戏。
    fn game(&mut self) -> &mut VoxelGame;
    /// 走一帧，连同和宿主的收发。
    fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput;
    /// 在玩家身边放一块，返回时宿主已经认下、画面上看得到。
    fn place(&mut self) -> Result<(BlockPos, BlockId), String>;
    /// 写盘，返回时已经落盘。
    fn save(&mut self) -> Result<(), String>;
}
