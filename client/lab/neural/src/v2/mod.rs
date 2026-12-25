//! 第二代递归特征神经时域超分（`mw-neural-tsr-v2`）。
//!
//! 保留 V1 [`crate::Correct`] 兼容，同时新增支持 `scratch`（无通用超分依赖）与 `correct`
//! 双模式的 [`TsrV2`]，并通过槽位复用、半精度 8 通道潜在状态与 10-10-10-2 历史打包将
//! 4K 推理逻辑显存控制在 220 MiB 以内。

mod buffers;
mod build;
mod layout;
mod record;
mod shaders;

pub use buffers::{estimate_v2_memory, MemoryReport, MAX_4K_BYTES};
pub use build::TsrV2;
pub use layout::{ARCH_V2_CORRECT, ARCH_V2_SCRATCH, LATENT_CHANNELS};
