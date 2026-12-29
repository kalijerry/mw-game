//! 新地表生物群系的核心纯规则契约（供后续服务端/客户端运行时直接复用）。
//!
//! 包含：蘑菇菌岛禁刷敌怪、昼夜开合眼花相位、苍林树心与拟木守卫绑定/注视静止判定、
//! 摧毁树心树脂掉落表、弹跳木耳骨粉放大与弹性跳台速度换算，以及飘瓣粒子类型。

use crate::surface_v2::catalog::SurfaceBiome;
use mw_world::Coord;

/// 游戏内一昼夜的标准刻数。
pub const DAY_CYCLE_TICKS: u64 = 24_000;
/// 眼花张开（进入黄昏/夜晚）的起始刻。
pub const NIGHT_START_TICK: u64 = 13_000;
/// 眼花闭合（进入清晨/白昼）的起始刻。
pub const NIGHT_END_TICK: u64 = 23_000;

/// 苍林树心被摧毁时的掉落族（树脂块族）。
pub const PALE_HEART_DROPS: [(&str, u32); 2] = [("resin_block", 2), ("pale_heart", 1)];

/// 飘落氛围粒子种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PetalKind {
    /// 樱紫花瓣。
    BlossomPetal,
    /// 秋林落叶（红/橙/黄）。
    AutumnLeaf,
    /// 苍白飘叶。
    PaleLeaf,
    /// 沼泽萤火微粒。
    FireflyMote,
}

/// 昼夜眼花开合相位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EyebloomPhase {
    /// 白昼闭合。
    Closed,
    /// 夜晚张开并发微光。
    Open,
}

/// 返回指定昼夜刻对应的眼花相位。
pub const fn eyebloom_phase_at(day_tick: u64) -> EyebloomPhase {
    let t = day_tick % DAY_CYCLE_TICKS;
    if t >= NIGHT_START_TICK && t < NIGHT_END_TICK {
        EyebloomPhase::Open
    } else {
        EyebloomPhase::Closed
    }
}

/// 指定昼夜刻是否处于夜间（守卫活跃与眼花张开窗口一致）。
pub const fn is_night_tick(day_tick: u64) -> bool {
    matches!(eyebloom_phase_at(day_tick), EyebloomPhase::Open)
}

/// 苍林树心与拟木守卫的绑定记录（使用 64 位 [`Coord`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaleHeartBinding {
    /// 树心方块所在世界坐标。
    pub heart: [Coord; 3],
    /// 生成绑定守卫时的昼夜刻。
    pub night_tick: u64,
}

/// 判定该群系是否允许自然刷新敌怪（蘑菇菌岛返回 `false`）。
pub const fn can_spawn_hostile_in(biome: SurfaceBiome) -> bool {
    biome.allows_hostile_spawn()
}

/// 判定夜间绑定树心是否应当生成苍林拟木守卫（每颗树心至多同时绑定 1 名）。
pub const fn should_spawn_pale_guard(
    biome: SurfaceBiome,
    day_tick: u64,
    heart_intact: bool,
    active_guards_for_heart: usize,
) -> bool {
    matches!(biome, SurfaceBiome::PaleWoodland)
        && is_night_tick(day_tick)
        && heart_intact
        && active_guards_for_heart == 0
}

/// 苍林拟木守卫“被注视时静止、背对时追击”的纯整数点积判定。
///
/// 当玩家视线向量 `look_dir` 与从玩家指向守卫的向量 `to_guard` 夹角足够小时
/// （`dot > 0` 且 `dot^2 >= 0.5 * |look|^2 * |to|^2`，约 ±45° 视锥），守卫保持静止。
pub fn pale_guard_is_frozen(look_dir: [i64; 3], to_guard: [i64; 3]) -> bool {
    let scale = |v: [i64; 3]| -> Option<[i128; 3]> {
        let max_abs = v.into_iter().map(i64::unsigned_abs).max()?;
        if max_abs == 0 {
            return None;
        }
        // 将最大分量缩至 < 2^29，保证三项平方和 < 2^60，二次积 < 2^121，无 i128 溢出。
        let shift = 35_u32.saturating_sub(max_abs.leading_zeros());
        let denom = 1_i128 << shift;
        Some(v.map(|c| i128::from(c) / denom))
    };
    let (Some(l), Some(g)) = (scale(look_dir), scale(to_guard)) else {
        return false;
    };
    let dot = l[0] * g[0] + l[1] * g[1] + l[2] * g[2];
    if dot <= 0 {
        return false;
    }
    let l2 = l[0] * l[0] + l[1] * l[1] + l[2] * l[2];
    let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
    l2 > 0 && g2 > 0 && dot * dot * 2 >= l2 * g2
}

/// 弹跳木耳大小两态（可由骨粉从小态放大为大态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BounceFungusSize {
    /// 小态（贴附树干）。
    Small,
    /// 大态（弹性跳台效果更强，且可用于炖菜配方）。
    Large,
}

/// 使用骨粉催熟弹跳木耳：小态升为大态，大态保持不变。
pub const fn bounce_fungus_grow(size: BounceFungusSize) -> BounceFungusSize {
    match size {
        BounceFungusSize::Small | BounceFungusSize::Large => BounceFungusSize::Large,
    }
}

/// 弹跳木耳作为跳台赋予实体向上的弹性初速度（单位：毫米/秒）。
pub const fn bounce_velocity_mm_s(size: BounceFungusSize) -> i32 {
    match size {
        BounceFungusSize::Small => 7_500,
        BounceFungusSize::Large => 11_500,
    }
}
