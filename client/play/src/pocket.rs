//! 试验地块在单机宿主里的接线。维度定义与生成器在 `mw-ruins`。
//!
//! 地块里用的还是真实物料，所以不需要寄存和清除。

// 旧档生成器目录与校验仍按预设名认地块（见 saving_meta）。
pub(crate) use mw_ruins::{plot_dim_world as plot_world, PLOT_PRESET};
