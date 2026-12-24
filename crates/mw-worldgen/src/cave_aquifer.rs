//! 槽位 `5b`：A7 承压暗河虹吸与气穴室子阶段（恒定水头与 `FLAG_LINED` 防水封壳）。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEA0..=0xEA5`），纯整数运算。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_pipeline::can_carve_at;
use crate::cave_zones::ZoneParams;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::portals::NoPortals;
use crate::v2_dispatch::{CaveBlocksV2, CavePass};
mod aquifer_for_node_ops;
pub use aquifer_for_node_ops::aquifer_for_node;

const VER: u32 = 2;
#[rustfmt::skip]
const DIRS16: [(i64, i64); 16] = [
    (1000, 0), (924, 383), (707, 707), (383, 924), (0, 1000), (-383, 924), (-707, 707), (-924, 383),
    (-1000, 0), (-924, -383), (-707, -707), (-383, -924), (0, -1000), (383, -924), (707, -707), (924, -383),
];
#[rustfmt::skip]
const N6: [(i64, i64, i64); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];

/// A7 高湿域门控盐值。
pub const SALT_A7_GATE: u32 = 0xEA0;
/// A7 承压水头盐值（`16..=26`）。
pub const SALT_A7_HEAD: u32 = 0xEA1;
/// A7 管轴横向弯折盐值。
pub const SALT_A7_WANDER: u32 = 0xEA2;
/// A7 顶高起伏盐值。
pub const SALT_A7_CEIL: u32 = 0xEA3;
/// A7 气穴穹室半径盐值（`7..=12`）。
pub const SALT_A7_BELL_R: u32 = 0xEA4;
/// A7 气穴鹅卵石滩噪声盐值。
pub const SALT_A7_COBBLE: u32 = 0xEA5;

/// A7 承压暗河虹吸环参数契约。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiphonLoop {
    /// 中心世界 X 坐标。
    pub x0: i64,
    /// 中心世界 Z 坐标。
    pub z0: i64,
    /// 定点单位方向 X（×1000）。
    pub ux: i64,
    /// 定点单位方向 Z（×1000）。
    pub uz: i64,
    /// 暗河总长（`64..=128`）。
    pub len: i64,
    /// 承压水头（`16..=26`，水面恒定 `<= h_head`）。
    pub h_head: i64,
    /// 至少 2 个气穴室轴向位置。
    pub bell_centers: [i64; 2],
    /// 闭顶淹没段长度，硬上限 `<= 14` 格。
    pub siphon_len: i64,
}

/// A7 腔体内格位填充类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// 承压水体（`y <= h_head`）。
    Water,
    /// 干顶气穴或绕掘裂隙空气。
    Air,
    /// 气穴边缘鹅卵石滩表层（`y == h_head + 1`）。
    Gravel,
    /// 气穴外环水下封壳岩体（`y <= h_head`）。
    Bank,
}

/// A7 完整施工实例（封装 [`SiphonLoop`] 及确定性截面参数）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AquiferSpec {
    /// 公开虹吸环契约参数。
    pub loop_cfg: SiphonLoop,
    /// 管半径（`3..=5`）。
    pub radius: i64,
    /// 两个气穴室半径（`7..=12`）。
    pub bell_r: [i64; 2],
    /// 开放暗河段中心线相对 `h_head` 的偏移（`0..=1`）。
    pub open_y_off: i64,
    /// 节点全局标识 `(rx, local, rz)`（用于弯折散列）。
    pub id: (i64, i64, i64),
}

impl AquiferSpec {
    /// 计算世界坐标 `(x, z)` 在暗河轴向与横向上的投影 `(s, perp)`。
    pub const fn project(&self, x: i64, z: i64) -> (i64, i64) {
        let lc = self.loop_cfg;
        let (dx, dz) = (x - lc.x0, z - lc.z0);
        let s = (dx * lc.ux + dz * lc.uz).div_euclid(1000);
        (s, (dx * -lc.uz + dz * lc.ux).div_euclid(1000))
    }

    /// 判定影响盒（含 2 格防水衬壳）是否与给定 AABB 相交。
    pub const fn in_aabb(&self, lo: (i64, i64, i64), hi: (i64, i64, i64)) -> bool {
        let [r0, r1] = self.bell_r;
        let (mb, lc) = (if r0 > r1 { r0 } else { r1 }, self.loop_cfg);
        let pad = lc.len / 2 + mb + 8;
        hi.0 >= lc.x0 - pad
            && lo.0 <= lc.x0 + pad
            && hi.2 >= lc.z0 - pad
            && lo.2 <= lc.z0 + pad
            && hi.1 >= lc.h_head - mb - 3
            && lo.1 <= lc.h_head + mb + 3
    }

    /// 计算轴向位置 `s` 处的横向弯折偏移（每 16 格节点线性插值，幅度 `<= 4`）。
    pub fn wander(&self, seed: i64, s: i64) -> i64 {
        let (k, t) = (s.div_euclid(16), s.rem_euclid(16));
        let base = hash3_versioned(VER, seed, SALT_A7_WANDER, self.id.0, self.id.1, self.id.2);
        let v = |i| {
            below(
                hash2_versioned(VER, seed, SALT_A7_WANDER, i, base as i64),
                9,
            ) as i64
                - 4
        };
        let a = v(k);
        a + (v(k + 1) - a) * t / 16
    }

    fn in_tube(&self, s: i64, dp: i64, y: i64, pad: i64) -> bool {
        let (lc, s0, r) = (
            self.loop_cfg,
            -(self.loop_cfg.siphon_len / 2),
            self.radius + pad,
        );
        let yc = if s >= s0 && s < s0 + lc.siphon_len {
            lc.h_head - self.radius - 1
        } else {
            lc.h_head + self.open_y_off
        };
        s.abs() <= lc.len / 2 + pad && dp * dp + (y - yc) * (y - yc) <= r * r
    }

    fn bell_any(&self, s: i64, dp: i64, y: i64, pad: i64) -> Option<(usize, i64)> {
        let dy = y - self.loop_cfg.h_head;
        [0, 1].into_iter().find_map(|i| {
            let (ds, r) = (s - self.loop_cfg.bell_centers[i], self.bell_r[i] + pad);
            let hd2 = ds * ds + dp * dp;
            (hd2 + dy * dy <= r * r).then_some((i, hd2))
        })
    }

    fn in_extended(&self, seed: i64, (x, y, z): (i64, i64, i64)) -> bool {
        let (s, perp) = self.project(x, z);
        let dp = perp - self.wander(seed, s);
        y <= self.loop_cfg.h_head + 2
            && (self.in_tube(s, dp, y, 2) || self.bell_any(s, dp, y, 2).is_some())
    }

    /// 纯函数判定世界格 `(x, y, z)` 的腔体填充类型（含 `can_carve_at` 上下限检查）。
    pub fn fill_at(&self, ctx: &GenCtx, (x, y, z): (i64, i64, i64)) -> Option<Fill> {
        let surf = ctx.height.surface(ctx.seed, x, z);
        if !can_carve_at(ctx, &NoPortals, x, y, z, surf) {
            return None;
        }
        let (s, perp) = self.project(x, z);
        let (dp, h) = (perp - self.wander(ctx.seed, s), self.loop_cfg.h_head);
        let (tube, bell) = (self.in_tube(s, dp, y, 0), self.bell_any(s, dp, y, 0));
        if !tube && bell.is_none() {
            return (s.abs() <= 1 && dp == 0 && (y == h + 1 || y == h + 2)).then_some(Fill::Air);
        }
        if let Some((i, hd2)) = bell.filter(|_| !tube && y <= h + 1) {
            let n = below(hash3_versioned(VER, ctx.seed, SALT_A7_COBBLE, x, 0, z), 3) as i64;
            let inner = self.bell_r[i] - (2 + n).clamp(2, 4);
            if hd2 >= inner * inner {
                return Some(if y <= h {
                    Fill::Bank
                } else if self.in_tube(s, dp, h, 0) {
                    Fill::Air
                } else {
                    Fill::Gravel
                });
            }
        }
        Some(if y <= h { Fill::Water } else { Fill::Air })
    }
}

/// 槽位 `5b` 子阶段：A7 承压暗河虹吸与气穴室。
#[derive(Clone, Copy, Debug, Default)]
pub struct AquiferPass;
