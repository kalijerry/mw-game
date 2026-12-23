//! A4 断层连贯分支矿脉与束胀富矿囊耦合强化（取代单格随机噪点撒矿）。
//!
//! 绑定 `version = 2` 与预留盐槽 `0xE7E`，严格跳过 `FLAG_PROTECT`、`FLAG_LINED` 与保护方块。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_mask::CaveMask;
use crate::fault_ore_hook::{faults_in_aabb, FaultPlane, A4_ORE_WALL_DEPTH, A4_Y_MAX, A4_Y_MIN};
use crate::generator::GenCtx;
use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::CaveBlocksV2;
use crate::vein_capsule::tri_wave_q10;
use crate::vein_host::{classify_host, HostRockKind};
use crate::vein_types::VEIN_VERSION;

/// 断层连贯脉带相位与分支调制盐值（落于 `0xE70..=0xE7F`）。
pub const SALT_FAULT_RIBBON: u32 = 0xE7E;

/// 判断 `(x, y, z)` 是否落在断层矿壁的连贯脉带/分支矿筋或束胀富矿囊内。
///
/// 整体矿壁命中率稳定维持在 `12%–26%`（高于既有 `>= 8%` 下限），
/// 且沿走向成带分布，相邻成脉连通率显著高于同密度纯随机撒点。
pub fn is_coherent_fault_ore(seed: i64, fp: &FaultPlane, x: i64, y: i64, z: i64) -> bool {
    let t = fp.strike_t(x, z);
    if t.abs() > fp.half_len {
        return false;
    }
    let d = fp.signed_distance(seed, x, y, z).abs();
    if !(fp.half_w..=fp.half_w + A4_ORE_WALL_DEPTH).contains(&d) {
        return false;
    }
    let phase = (hash3_versioned(VEIN_VERSION, seed, SALT_FAULT_RIBBON, fp.px, fp.py, fp.pz)
        & 0x3FF) as i64;
    // 主脉带：沿走向缓慢起伏，厚度 2 格左右形成连续矿筋。
    let center_y = fp.py + tri_wave_q10(phase + t * 24) * 10 / 1024;
    let dist_main = (y - center_y).abs();
    if dist_main <= 1 {
        return true;
    }
    // 次级斜交分支矿筋：每隔约 20 格自中心脉带分叉，确保连贯成网。
    let branch_phase = (phase + t * 48 - y * 28).rem_euclid(1024);
    if branch_phase < 96 && dist_main <= 12 {
        return true;
    }
    // 束胀富矿囊：在波峰附近偶尔加厚至整壁宽。
    let swell = tri_wave_q10(phase + t * 32);
    swell > 760 && dist_main <= 3
}

/// 按宿主岩类别与深度选择断层脉主导矿种。
pub fn pick_fault_ore(
    p: &Palette,
    host: HostRockKind,
    y: i64,
    seed: i64,
    fp: &FaultPlane,
) -> BlockId {
    let h = hash3_versioned(VEIN_VERSION, seed, SALT_FAULT_RIBBON, fp.px, y, fp.pz);
    let pick = below(h, 100);
    match host {
        HostRockKind::Carbonate => {
            if pick < 55 {
                p.ore[4] // zinc
            } else {
                p.extended_ores.get("ore_lead").unwrap_or(p.ore[4])
            }
        }
        HostRockKind::Basaltic => {
            if pick < 50 {
                p.ore[5] // nickel
            } else {
                p.ore[1] // copper
            }
        }
        HostRockKind::DeepSilicate => {
            if y < 24 && pick < 30 {
                p.extended_ores.get("ore_tungsten").unwrap_or(p.ore[0])
            } else if pick < 65 {
                p.ore[0] // iron
            } else {
                p.ore[6] // sulfur
            }
        }
        HostRockKind::Sandstone => {
            if pick < 55 {
                p.ore[7] // quartz
            } else {
                p.ore[1] // copper
            }
        }
        _ => {
            if pick < 50 {
                p.ore[0]
            } else if pick < 80 {
                p.ore[1]
            } else {
                p.ore[3]
            }
        }
    }
}

/// 在给定可选 [`CaveMask`] 与 [`CaveBlocksV2`] 约束下将连贯断层分支脉写入区块。
pub fn apply_fault_veins_with(
    ctx: &GenCtx,
    mask: Option<&CaveMask>,
    opt: Option<&CaveBlocksV2>,
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let faults = faults_in_aabb(
        ctx.seed,
        ox,
        oy,
        oz,
        ox + SIZE - 1,
        oy + SIZE - 1,
        oz + SIZE - 1,
    );
    if faults.is_empty() {
        return;
    }
    let p = ctx.palette;
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let surf = ctx.height.surface(ctx.seed, x, z);
            let (y0, y1) = (
                oy.max(A4_Y_MIN).max(1),
                (oy + SIZE - 1).min(A4_Y_MAX).min(surf - 4),
            );
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            for y in y0..=y1 {
                let ly = (y - oy) as usize;
                if mask.is_some_and(|m| m.is_protected(lx, ly, lz)) {
                    continue;
                }
                let Some(cur) = chunk.get(x, y, z) else {
                    continue;
                };
                let host = classify_host(p, opt, cur);
                if host == HostRockKind::Other {
                    continue;
                }
                if let Some(fp) = faults
                    .iter()
                    .find(|fp| is_coherent_fault_ore(ctx.seed, fp, x, y, z))
                {
                    chunk.set(x, y, z, pick_fault_ore(p, host, y, ctx.seed, fp));
                }
            }
        }
    }
}

/// 使用默认 `CaveBlocksV2` 缺省槽位执行连贯断层分支脉耦合。
pub fn apply_fault_veins(ctx: &GenCtx, mask: Option<&CaveMask>, chunk: &mut dyn ChunkAccess) {
    apply_fault_veins_with(ctx, mask, None, chunk);
}
