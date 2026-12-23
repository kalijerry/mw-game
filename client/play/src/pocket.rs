//! 试验地块在单机宿主里的接线。维度定义与生成器在 `mw-ruins`。
//!
//! 地块里用的还是真实物料，所以不需要寄存和清除。

use crate::dimension_travel::DimensionRegistry;

pub(crate) use mw_ruins::{plot_dim_world as plot_world, PLOT_PRESET};

/// 把地块维度登记进每一局认得的维度里。
pub(crate) fn register(registry: &mut DimensionRegistry) {
    registry
        .register(mw_ruins::plot_dimension())
        .expect("试验地块只登记一次");
}
