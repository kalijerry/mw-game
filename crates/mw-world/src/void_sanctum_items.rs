//! 终境虚空圣所的折跃果瞬移偏移与壳塔炮台追踪弹分裂规则。
//!
//! 本模块为纯底座确定性规则，不依赖图形、线程或墙钟时间；所有世界格坐标统一使用 64 位 [`Coord`]。

use crate::coords::{BlockPos, Coord, HORIZONTAL_LIMIT};

/// 折跃果单次短距瞬移的最大水平偏移（格）。
pub const WARP_FRUIT_MAX_HORIZONTAL_RANGE: Coord = 8;
/// 折跃果单次短距瞬移的最大垂直偏移（格）。
pub const WARP_FRUIT_MAX_VERTICAL_RANGE: Coord = 8;
/// 单次食用折跃果最多生成的候选偏移数量。
pub const WARP_FRUIT_MAX_ATTEMPTS: usize = 16;

/// 壳塔追踪弹命中目标后赋予漂浮效果的持续刻数（10 秒 @ 20 tps）。
pub const SHELL_TURRET_FLOAT_TICKS: u32 = 200;
/// 壳塔炮台分裂增殖后的最小冷却刻数。
pub const SHELL_TURRET_SPLIT_COOLDOWN_TICKS: u32 = 20;
/// 附近区域允许壳塔分裂增殖的最大同类数量。
pub const SHELL_TURRET_MAX_DENSITY_NEARBY: u32 = 5;
/// 壳塔炮台默认最大生命值。
pub const SHELL_TURRET_MAX_HEALTH: u32 = 30;

/// 弹丸类别（用于区分壳塔追踪弹与其他弹丸）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProjectileKind {
    /// 壳塔炮台发射的漂浮追踪弹。
    ShellTurretBolt,
    /// 其他弹丸。
    Other,
}

/// 壳塔炮台受击时的分裂增殖状态快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShellTurretState {
    /// 当前生命值。
    pub hp: u32,
    /// 最大生命值。
    pub max_hp: u32,
    /// 壳体是否张开（闭壳状态下不可分裂）。
    pub shell_open: bool,
    /// 距离下次可分裂的剩余冷却刻数。
    pub split_cooldown_ticks: u32,
    /// 附近已存在的同类壳塔数量。
    pub nearby_same_kind: u32,
}

/// 壳塔炮台被弹丸命中后的分裂增殖判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TurretSplitOutcome {
    /// 满足全部条件，触发分裂增殖。
    Split {
        /// 新生成子体的初始生命值。
        child_hp: u32,
        /// 本次分裂后双方应进入的冷却刻数。
        cooldown_ticks: u32,
    },
    /// 命中弹丸不是同类壳塔追踪弹。
    WrongProjectile,
    /// 壳塔当前处于闭壳防御态。
    TargetClosed,
    /// 仍在分裂冷却期内。
    OnCooldown,
    /// 附近同类壳塔数量已达到密度上限。
    DensityCapReached,
    /// 当前生命值过低（低于最大生命值的一半）或已阵亡。
    HealthTooLow,
}

/// 确定性 SplitMix64 伪随机混合步进。
const fn mix_u64(mut state: u64) -> u64 {
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    state ^ (state >> 31)
}

/// 将无符号混合值映射至 `[-span, span]` 区间。
const fn signed_range(raw: u64, span: Coord) -> Coord {
    if span <= 0 {
        return 0;
    }
    let width = (span as u64).saturating_mul(2).saturating_add(1);
    let idx = (raw % width) as Coord;
    idx - span
}

/// 生成折跃果短距随机瞬移的确定性候选偏移列表 `[dx, dy, dz]`。
///
/// 相同 `(seed, tick, attempts)` 始终产生完全一致的序列；返回列表长度不超过
/// [`WARP_FRUIT_MAX_ATTEMPTS`]，且不会包含全零原地偏移 `[0, 0, 0]`。
pub fn warp_fruit_candidate_offsets(seed: u64, tick: u64, attempts: usize) -> Vec<[Coord; 3]> {
    let count = attempts.min(WARP_FRUIT_MAX_ATTEMPTS);
    let mut out = Vec::with_capacity(count);
    let base = seed ^ tick.wrapping_mul(0x9e37_79b9_7f4a_7c15);

    for i in 0..count {
        let s = base.wrapping_add((i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut dx = signed_range(mix_u64(s ^ 0x11a5), WARP_FRUIT_MAX_HORIZONTAL_RANGE);
        let dy = signed_range(mix_u64(s ^ 0x22b6), WARP_FRUIT_MAX_VERTICAL_RANGE);
        let dz = signed_range(mix_u64(s ^ 0x33c7), WARP_FRUIT_MAX_HORIZONTAL_RANGE);
        if dx == 0 && dy == 0 && dz == 0 {
            dx = 1;
        }
        out.push([dx, dy, dz]);
    }
    out
}

/// 基于起点坐标计算折跃果短距瞬移的候选目标格坐标列表。
///
/// 水平分量采用饱和加减并钳制在 `[-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT]` 内。
pub fn warp_fruit_target_positions(
    origin: BlockPos,
    seed: u64,
    tick: u64,
    attempts: usize,
) -> Vec<BlockPos> {
    warp_fruit_candidate_offsets(seed, tick, attempts)
        .into_iter()
        .map(|[dx, dy, dz]| {
            BlockPos::new(
                origin
                    .x
                    .saturating_add(dx)
                    .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
                origin.y.saturating_add(dy),
                origin
                    .z
                    .saturating_add(dz)
                    .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
            )
        })
        .collect()
}

/// 计算壳塔追踪弹命中后应赋予目标的漂浮效果持续刻数。
///
/// 仅当弹丸为 [`ProjectileKind::ShellTurretBolt`] 且未被盾牌格挡时返回 [`SHELL_TURRET_FLOAT_TICKS`]。
pub const fn shell_turret_float_ticks_on_hit(kind: ProjectileKind, blocked_by_shield: bool) -> u32 {
    match kind {
        ProjectileKind::ShellTurretBolt if !blocked_by_shield => SHELL_TURRET_FLOAT_TICKS,
        ProjectileKind::ShellTurretBolt | ProjectileKind::Other => 0,
    }
}

/// 判定壳塔炮台被弹丸命中后是否触发分裂增殖。
pub const fn evaluate_shell_turret_split(
    kind: ProjectileKind,
    state: &ShellTurretState,
) -> TurretSplitOutcome {
    if !matches!(kind, ProjectileKind::ShellTurretBolt) {
        return TurretSplitOutcome::WrongProjectile;
    }
    if !state.shell_open {
        return TurretSplitOutcome::TargetClosed;
    }
    if state.split_cooldown_ticks > 0 {
        return TurretSplitOutcome::OnCooldown;
    }
    if state.nearby_same_kind >= SHELL_TURRET_MAX_DENSITY_NEARBY {
        return TurretSplitOutcome::DensityCapReached;
    }
    if state.max_hp == 0 || state.hp == 0 || (state.hp as u64) * 2 < (state.max_hp as u64) {
        return TurretSplitOutcome::HealthTooLow;
    }
    TurretSplitOutcome::Split {
        child_hp: state.max_hp,
        cooldown_ticks: SHELL_TURRET_SPLIT_COOLDOWN_TICKS,
    }
}

/// 推进壳塔炮台的分裂冷却刻数。
pub fn step_shell_turret_cooldown(state: &mut ShellTurretState, elapsed_ticks: u32) {
    state.split_cooldown_ticks = state.split_cooldown_ticks.saturating_sub(elapsed_ticks);
}
