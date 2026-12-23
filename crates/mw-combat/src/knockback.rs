//! 纯整数的击退冲量、抗性与受击物理步进规则。
//!
//! 单机与独立服务端共用同一套整数运算（毫米、毫米每秒、毫秒、千分比），
//! 保证不同更新频率与推进切分下得到完全一致的落点与速度。

use mw_coord::Coord;

pub use crate::knockback_sweep::{on_ground, step_knockback_body, sweep_horizontal};

/// 生物受近战命中后的无敌时间（游戏毫秒）。
pub const MELEE_INVULN_MS: u64 = 400;
/// 服务端每名玩家两次近战攻击之间的最小间隔（游戏毫秒）。
pub const PLAYER_ATTACK_COOLDOWN_MS: u64 = 400;
/// 击退期间 AI 暂停主动移动的时长（游戏毫秒）。
pub const KNOCKBACK_STUN_MS: u64 = 300;
/// 击退物理固定子步长（游戏毫秒），与敌怪行动步长一致。
pub const KNOCKBACK_STEP_MS: u64 = 50;
/// 单次追赶允许的最大击退步数。
pub const KNOCKBACK_MAX_STEPS: u64 = 40;
/// 击退抛物线重力加速度（毫米每二次方秒），取底座统一物理的主世界基准。
pub const KNOCKBACK_GRAVITY_MM_S2: i64 = (mw_physics::DEFAULT_BASE_GRAVITY * 1_000.0) as i64;
/// 落地后的水平地面摩擦减速度：普通地面动摩擦系数 0.75 乘重力（毫米每二次方秒）。
pub const KNOCKBACK_GROUND_FRICTION_MM_S2: i64 = KNOCKBACK_GRAVITY_MM_S2 * 3 / 4;
/// 击退水平或爆炸合成速度上限（毫米每秒），确保每步位移小于一格不穿墙。
pub const MAX_KNOCKBACK_SPEED_MM_S: i64 = 18_000;
/// 下落终端速度上限（毫米每秒）。
pub const TERMINAL_FALL_MM_S: i64 = 55_000;

/// 武器基础击退参数（纯规则数据）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnockbackProfile {
    /// 水平基础击退速度（毫米每秒）。
    pub horiz_mm_s: i32,
    /// 竖直基础击退速度（毫米每秒）。
    pub vert_mm_s: i32,
    /// 疾跑攻击时额外叠加的水平击退速度（毫米每秒）。
    pub sprint_horiz_mm_s: i32,
}

/// 默认武器击退参数：水平 6 米/秒、竖直 2.77 米/秒（统一重力下仍抬起约 0.19 格），
/// 疾跑另加 2 米/秒。
pub const DEFAULT_WEAPON_KNOCKBACK: KnockbackProfile = KnockbackProfile {
    horiz_mm_s: 6_000,
    vert_mm_s: 2_770,
    sprint_horiz_mm_s: 2_000,
};

/// 敌对生物命中玩家时的基础击退参数：水平 5 米/秒、竖直 2.77 米/秒，无疾跑加成。
pub const MOB_ATTACK_KNOCKBACK: KnockbackProfile = KnockbackProfile {
    horiz_mm_s: 5_000,
    vert_mm_s: 2_770,
    sprint_horiz_mm_s: 0,
};

/// 计算近战命中时的击退初速度（毫米每秒）。
///
/// 水平方向由 `attacker_mm` 指向 `target_mm`；两者水平重合时只保留竖直上抛。
/// `resistance_permille` 取值 `0..=1000`（超过按 `1000` 夹紧），为 `1000` 时返回零向量。
pub fn melee_impulse(
    attacker_mm: [Coord; 3],
    target_mm: [Coord; 3],
    profile: KnockbackProfile,
    sprinting: bool,
    resistance_permille: u16,
) -> [i32; 3] {
    let keep = 1_000i64 - i64::from(resistance_permille.min(1_000));
    if keep == 0 {
        return [0, 0, 0];
    }
    let dx = i64::from(target_mm[0]) - i64::from(attacker_mm[0]);
    let dz = i64::from(target_mm[2]) - i64::from(attacker_mm[2]);
    let dist_sq = i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz);
    let sprint_bonus = if sprinting {
        i64::from(profile.sprint_horiz_mm_s)
    } else {
        0
    };
    let horiz = (i64::from(profile.horiz_mm_s) + sprint_bonus) * keep / 1_000;
    let vert = i64::from(profile.vert_mm_s) * keep / 1_000;
    if dist_sq == 0 {
        return [0, vert as i32, 0];
    }
    let dist = (dist_sq as u128).isqrt() as i128;
    let vx = (i128::from(dx) * i128::from(horiz) / dist) as i32;
    let vz = (i128::from(dz) * i128::from(horiz) / dist) as i32;
    [vx, vert as i32, vz]
}

/// 根据爆炸冲击波 `push` 方向与强度 `force` 计算击退初速度（毫米每秒）。
///
/// 与玩家爆炸推力口径一致：`normalize(push) + (0, 0.35, 0)` 后再归一化，
/// 速度取 `min(force / 6, 18)` 米/秒并按生物抗性衰减。
pub fn blast_impulse(push: [i32; 3], force: u16, resistance_permille: u16) -> [i32; 3] {
    let keep = 1_000i64 - i64::from(resistance_permille.min(1_000));
    if keep == 0 || force == 0 {
        return [0, 0, 0];
    }
    let speed = (i64::from(force) * 1_000 / 6).min(MAX_KNOCKBACK_SPEED_MM_S) * keep / 1_000;
    if speed == 0 {
        return [0, 0, 0];
    }
    let len_sq: i128 = push.iter().map(|&v| i128::from(v) * i128::from(v)).sum();
    let mut dir = if len_sq > 0 {
        let len = (len_sq as u128).isqrt() as i128;
        push.map(|v| i128::from(v) * 1_000 / len)
    } else {
        [0, 0, 0]
    };
    dir[1] += 350;
    let dir_sq: i128 = dir.iter().map(|&v| v * v).sum();
    if dir_sq == 0 {
        return [0, 0, 0];
    }
    let dir_len = (dir_sq as u128).isqrt() as i128;
    dir.map(|v| (v * i128::from(speed) / dir_len) as i32)
}

/// 将新冲量叠加到已有速度上，并将合成速率夹紧在 [`MAX_KNOCKBACK_SPEED_MM_S`] 内。
pub fn combine_knockback_vel(current: [i32; 3], impulse: [i32; 3]) -> [i32; 3] {
    let sum = [0, 1, 2].map(|i| i128::from(current[i]) + i128::from(impulse[i]));
    let len_sq: i128 = sum.iter().map(|&v| v * v).sum();
    let max = i128::from(MAX_KNOCKBACK_SPEED_MM_S);
    if len_sq <= max * max {
        return sum.map(|v| v as i32);
    }
    let len = (len_sq as u128).isqrt() as i128;
    sum.map(|v| (v * max / len) as i32)
}

/// 枚举 `from_ms`（不含）到 `to_ms`（含）之间对齐到 [`KNOCKBACK_STEP_MS`] 的推进时刻。
pub fn knockback_steps(from_ms: u64, to_ms: u64) -> impl Iterator<Item = u64> {
    let last = to_ms / KNOCKBACK_STEP_MS;
    let first =
        (from_ms / KNOCKBACK_STEP_MS + 1).max((last + 1).saturating_sub(KNOCKBACK_MAX_STEPS));
    (first..=last).map(|n| n * KNOCKBACK_STEP_MS)
}
