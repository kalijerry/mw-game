//! 实验版的 A模型：自己训练的小网络做两倍超分，整个推理是计算着色器，不带推理库。
//!
//! 实现 [`Upscaler`]，由宿主经 [`mw_graphics::Renderer::set_upscaler`] 装上。输入约定与内置超分相同，
//! 另外要求颜色是线性亮度、渲染比例 50%。任何一步不成都返回原因，引擎退回原来的超分。
//!
//! 目前只认结构 [`ARCH`]（#2714 的重建分支）；权重格式见 [`Weights`]。
#![warn(missing_docs)]

mod gpu;
mod plan;
mod record;
mod weights;

pub use record::Neural;
pub use weights::Weights;

/// 本包认得的网络结构名。
pub const ARCH: &str = "mw-recon-filter-v1";

/// 随游戏编进去的权重。
pub const BUILTIN: &[u8] = include_bytes!("../weights/recon-filter-v1.mwnn");
