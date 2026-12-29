//! 铭刻附魔运行期纯整数效果换算与几何扫描函数。
//!
//! 覆盖：采掘速度（过热/水下/潮汐气囊）、羽落/借风滑翔、踏熔减伤、
//! 荆棘震荡脉冲、`area_work`（潜行降级 1×1）、`vein_chain` 六邻域 BFS 与踏步偏移。

use crate::runtime::{
    OVERHEAT_SPEED_PERMILLE, THORN_SHOCK_DAMAGE_PERMILLE, WIND_GLIDE_SAFE_FALL_BONUS,
};
use crate::types::MAX_VEIN_CHAIN;
use std::collections::{BTreeSet, VecDeque};

pub use crate::runtime_combat::{
    crossbow_reload_ms, effective_mine_speed_with_aqua_dig, plunder_extra_drops,
    sweep_damage_permille, ward_damage_after, weapon_damage_with_enchants, xp_mend_repair,
    WardKind, BASE_SWEEP_PERMILLE, MEND_WEAR_PER_XP, WARD_MAX_PERMILLE, WARD_PER_LEVEL_PERMILLE,
};

/// 纯整数计算生效的采掘速度倍率（千分比，下限 `100‰`）。
///
/// 过热时速度降为 `500‰`；水下默认减速为 `500‰`，有 `aqua_breath` 时减半至 `750‰`。
pub fn effective_mine_speed_permille(
    base_bonus: i32,
    overheated: bool,
    underwater: bool,
    aqua_breath_level: u8,
) -> i32 {
    let mut mult = if overheated {
        OVERHEAT_SPEED_PERMILLE
    } else {
        1_000i32.saturating_add(base_bonus)
    };
    if underwater {
        let water_mult = if aqua_breath_level > 0 { 750 } else { 500 };
        mult = mult.saturating_mul(water_mult) / 1_000;
    }
    mult.max(100)
}

/// 计算 `feather_drop` 与 `WindGlide` 共鸣减免后的坠落伤害（与护甲穿透正交）。
pub fn apply_feather_drop_damage(
    raw: u32,
    fall_reduction_permille: u16,
    wind_glide_active: bool,
    fall_blocks: u32,
) -> u32 {
    if raw == 0 {
        return 0;
    }
    if wind_glide_active && fall_blocks <= 3 + WIND_GLIDE_SAFE_FALL_BONUS {
        return 0;
    }
    let keep = 1_000u32.saturating_sub(u32::from(fall_reduction_permille.min(1_000)));
    if keep == 0 {
        return 0;
    }
    (u64::from(raw) * u64::from(keep) / 1_000) as u32
}

/// 计算 `magma_walk` 或 `FrostMagma` 减免后的接触熔岩伤害。
pub fn apply_magma_damage(raw: u32, magma_reduction_permille: u16) -> u32 {
    if raw == 0 {
        return 0;
    }
    let keep = 1_000u32.saturating_sub(u32::from(magma_reduction_permille.min(1_000)));
    (u64::from(raw) * u64::from(keep) / 1_000) as u32
}

/// 计算 `ThornShock` 共鸣反震脉冲伤害（受击原伤害的 `300‰`，非零受击至少 `1` 点）。
pub fn thorn_shock_pulse_damage(raw_hit: u32) -> u32 {
    if raw_hit == 0 {
        return 0;
    }
    ((u64::from(raw_hit) * u64::from(THORN_SHOCK_DAMAGE_PERMILLE)) / 1_000).max(1) as u32
}

/// 按击中面返回 `area_work` 的扩展偏移坐标。潜行或等级 0 一律降级为 `1×1`。
///
/// 面编号：0/1 为 ±X，2/3 为 ±Y，4/5 为 ±Z。
pub fn area_work_offsets(level: u8, face: u8, sneaking: bool) -> Vec<[i32; 3]> {
    if level == 0 || sneaking {
        return vec![[0, 0, 0]];
    }
    let (u, v) = match face {
        0 | 1 => ([0, 1, 0], [0, 0, 1]),
        2 | 3 => ([1, 0, 0], [0, 0, 1]),
        _ => ([1, 0, 0], [0, 1, 0]),
    };
    let mut out = Vec::new();
    let v_range = if level >= 2 { -1..=1 } else { 0..=0 };
    for dv in v_range {
        for du in -1..=1 {
            out.push([
                u[0] * du + v[0] * dv,
                u[1] * du + v[1] * dv,
                u[2] * du + v[2] * dv,
            ]);
        }
    }
    out
}

/// 固定六邻域顺序（`+x, -x, +y, -y, +z, -z`）的确定性 `vein_chain` 广度优先遍历。
///
/// 返回包含 `origin` 在内的至多 `limit.min(MAX_VEIN_CHAIN)` 个匹配坐标。
pub fn vein_chain_bfs<F>(origin: [i64; 3], limit: u16, mut matches: F) -> Vec<[i64; 3]>
where
    F: FnMut([i64; 3]) -> bool,
{
    let cap = usize::from(limit.min(MAX_VEIN_CHAIN));
    if cap == 0 || !matches(origin) {
        return Vec::new();
    }
    const DIRS: [[i64; 3]; 6] = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    let mut out = Vec::new();
    visited.insert(origin);
    queue.push_back(origin);
    while let Some(cur) = queue.pop_front() {
        out.push(cur);
        if out.len() >= cap {
            break;
        }
        for d in DIRS {
            let (Some(nx), Some(ny), Some(nz)) = (
                cur[0].checked_add(d[0]),
                cur[1].checked_add(d[1]),
                cur[2].checked_add(d[2]),
            ) else {
                continue;
            };
            let next = [nx, ny, nz];
            if visited.insert(next) && matches(next) {
                queue.push_back(next);
            }
        }
    }
    out
}

/// 返回 `frost_stride` / `magma_walk` 以脚下一格为中心的方形偏移（`dy = -1`）。
pub fn stride_offsets(radius: u8) -> Vec<[i32; 3]> {
    if radius == 0 {
        return Vec::new();
    }
    let r = i32::from(radius.min(2));
    let mut out = Vec::new();
    for dz in -r..=r {
        for dx in -r..=r {
            out.push([dx, -1, dz]);
        }
    }
    out
}
