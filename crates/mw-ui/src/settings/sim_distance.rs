//! 模拟距离的默认值和合法区间。

/// 模拟距离在视距允许时的下限（区块）。
pub const MIN_SIM_CHUNKS: u32 = 4;
/// 模拟距离的桌面默认值上限（区块）。
pub const DEFAULT_SIM_CHUNKS: u32 = 8;
/// 给定渲染距离时，模拟距离的默认推荐值：`min(render_distance, 8)`。
pub const fn default_sim_distance(render_distance: u32) -> u32 {
    if render_distance < DEFAULT_SIM_CHUNKS {
        render_distance
    } else {
        DEFAULT_SIM_CHUNKS
    }
}

/// 给定渲染距离时，模拟距离的合法闭区间 `[lo, hi]`。
/// 当渲染距离低于 [`MIN_SIM_CHUNKS`] 时，上下界同时跟随渲染距离收敛。
pub const fn sim_distance_bounds(render_distance: u32) -> (u32, u32) {
    let hi = if render_distance < 1 {
        1
    } else {
        render_distance
    };
    let lo = if hi < MIN_SIM_CHUNKS {
        hi
    } else {
        MIN_SIM_CHUNKS
    };
    (lo, hi)
}
