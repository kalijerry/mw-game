//! `Renderer` 的光影档位、MetalFX 超分状态与帧生成控制公开方法。

use crate::tier::{GenerationMode, GenerationState, PresentedCounts, Tier};
use crate::types::UpscaleMode;
use crate::Renderer;

impl Renderer {
    /// 设置当前光影档位（[`Tier`]）。
    pub fn set_tier(&mut self, tier: Tier) -> Result<(), String> {
        self.inner.set_tier(tier)
    }

    /// 返回当前实际生效的光影档位。
    pub fn tier(&self) -> Tier {
        self.inner.tier()
    }

    /// 当前是否处于分层光影档位（`Low` 及以上）。
    pub fn is_layered(&self) -> bool {
        self.inner.tier().is_layered()
    }

    /// 返回最近实际生效的 MetalFX 超分模式（可能与请求的 [`Self::upscale_mode`] 不同）。
    pub fn upscale_active_mode(&self) -> UpscaleMode {
        self.inner.upscale_active_mode()
    }

    /// 若请求的超分算法被后端拒绝或发生回退，返回可读原因。
    pub fn upscale_refused(&self) -> Option<&str> {
        self.inner.upscale_refused()
    }

    /// 若帧生成启用失败或运行中出错被卸载，返回可读原因。
    pub fn frame_generation_problem(&self) -> Option<&str> {
        self.inner.frame_generation_problem()
    }

    /// 设置帧生成目标刷新率上限（`None` 表示不限）。
    pub fn set_generation_limit(&mut self, limit: Option<u32>) {
        self.inner.set_generation_limit(limit);
    }

    /// 设置帧生成运行模式（自动 / 暂停 / 始终）。
    pub fn set_generation_mode(&mut self, mode: GenerationMode) {
        self.inner.set_generation_mode(mode);
    }

    /// 返回最近一帧的帧生成运行状态（未启用时返回 `None`）。
    pub fn generation_state(&self) -> Option<GenerationState> {
        self.inner.generation_state()
    }

    /// 返回帧生成累计送出的真实帧与生成帧计数（未启用时返回 `None`）。
    pub fn presented(&self) -> Option<PresentedCounts> {
        self.inner.presented()
    }

    /// 返回平滑后的真实帧与生成帧间隔（毫秒）；未启用或样本不足时返回 `None`。
    pub fn presented_gaps(&self) -> Option<[f32; 2]> {
        self.inner.presented_gaps()
    }

    /// 卸载帧插值器并清除状态与错误记录。
    pub fn remove_frame_generator(&mut self) {
        self.inner.remove_frame_generator();
    }

    /// 开关同步 GPU 时间戳采样（供双后端对照基准测量 `GPUStartTime..GPUEndTime`）。
    pub fn set_measure_gpu(&mut self, on: bool) {
        self.inner.set_measure_gpu(on);
    }

    /// 返回当前 `MTLDevice` 已分配的 GPU 资源字节数（非 macOS 返回 `None`）。
    pub fn allocated_bytes(&self) -> Option<u64> {
        self.inner.allocated_bytes()
    }
}
