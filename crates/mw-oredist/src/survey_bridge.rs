//! 多阶勘探纯规则桥接：地质锤单点采样、微震三角定位、岩芯柱深度编录与 `v2` 扫描桥接。
//!
//! 全部使用纯整数运算（零浮点、零墙钟、零随机），与线程数和区块加载顺序无关。
#![deny(missing_docs)]

use crate::query::{estimate_grade_tier, VeinDepositInfo};
use crate::world_ore::DepositInfo;
use mw_worldgen::vein_grade::GradeTier;

/// 八风向走向方位词表（编号 `0..=7`）。
pub const STRIKE_WORDS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

/// 将整数主轴向量 `[dx, dy, dz]` 量化为八风向走向编号（`0..=7`，纯整数无浮点）。
pub fn strike_dir_index(axis: [i64; 3]) -> u8 {
    let (dx, dz) = (i128::from(axis[0]), i128::from(axis[2]));
    if dx == 0 && dz == 0 {
        return 0;
    }
    let ax = dx.abs();
    let az = dz.abs();
    // 2:1 近似 tan(22.5°)=0.414，纯整数八扇区划分。
    if ax * 5 <= az * 2 {
        if dz < 0 {
            0
        } else {
            4
        }
    } else if az * 5 <= ax * 2 {
        if dx > 0 {
            2
        } else {
            6
        }
    } else if dx > 0 && dz < 0 {
        1
    } else if dx > 0 {
        3
    } else if dz > 0 {
        5
    } else {
        7
    }
}

/// 阶段 1：地质锤单点敲击采样结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HammerSample {
    /// 局部品位壳层。
    pub grade: GradeTier,
    /// 走向方位编号（`0..=7`）。
    pub strike_dir: u8,
    /// 走向方位词（`N`/`NE`/…）。
    pub strike_word: &'static str,
    /// 伴生矿名提示（排除主矿后的首个伴生项）。
    pub companion_hint: Option<String>,
}

/// 执行阶段 1 地质锤采样（不破坏矿体）。
pub fn hammer_sample(info: &VeinDepositInfo, ratio_q10: i64, is_stringer: bool) -> HammerSample {
    let strike_dir = strike_dir_index(info.axis);
    let companion_hint = info.base.comp.iter().skip(1).map(|(n, _)| n.clone()).next();
    HammerSample {
        grade: estimate_grade_tier(ratio_q10, is_stringer),
        strike_dir,
        strike_word: STRIKE_WORDS[usize::from(strike_dir)],
        companion_hint,
    }
}

/// 阶段 2：单次微震/声波反射测点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeismicPing {
    /// 测点世界坐标。
    pub origin: [i64; 3],
    /// 测得的整数目标斜距（格）。
    pub distance: u64,
}

fn sq_dist(a: [i64; 3], b: [i64; 3]) -> i128 {
    let dx = i128::from(a[0]) - i128::from(b[0]);
    let dy = i128::from(a[1]) - i128::from(b[1]);
    let dz = i128::from(a[2]) - i128::from(b[2]);
    dx * dx + dy * dy + dz * dz
}

/// 阶段 2：基于 2–3 个微震反射弧测点的纯整数三角定位候选解算。
///
/// 在测点包围盒内按由粗到细步长最小化距离残差平方和，零浮点且结果唯一确定。
pub fn triangulate_seismic(pings: &[SeismicPing]) -> Option<[i64; 3]> {
    if pings.len() < 2 {
        return None;
    }
    let max_d = pings.iter().map(|p| p.distance).max()? as i64;
    let pad = max_d.min(96);
    let (mut lo, mut hi) = (pings[0].origin, pings[0].origin);
    for p in pings {
        for i in 0..3 {
            lo[i] = lo[i].min(p.origin[i].saturating_sub(pad));
            hi[i] = hi[i].max(p.origin[i].saturating_add(pad));
        }
    }
    // 地表等高测点阵列按地下反射半空间解算，消除天空镜像多解。
    if pings.iter().all(|p| p.origin[1] == pings[0].origin[1]) {
        hi[1] = hi[1].min(pings[0].origin[1]);
    }
    let err = |pt: [i64; 3]| -> i128 {
        pings
            .iter()
            .map(|p| {
                let d = sq_dist(pt, p.origin).isqrt();
                let diff = d - i128::from(p.distance);
                diff * diff
            })
            .sum()
    };
    let mut best = [
        ((i128::from(lo[0]) + i128::from(hi[0])) / 2) as i64,
        ((i128::from(lo[1]) + i128::from(hi[1])) / 2) as i64,
        ((i128::from(lo[2]) + i128::from(hi[2])) / 2) as i64,
    ];
    let mut best_e = err(best);
    // 粗扫（步长 16）→ 细化（步长 4 → 1），保持确定性与可控耗时。
    for step in [16_i64, 4, 1] {
        let span = if step == 16 { pad } else { step * 4 };
        let base = best;
        let mut z = (base[2] - span).max(lo[2]);
        while z <= (base[2] + span).min(hi[2]) {
            let mut y = (base[1] - span).max(lo[1]);
            while y <= (base[1] + span).min(hi[1]) {
                let mut x = (base[0] - span).max(lo[0]);
                while x <= (base[0] + span).min(hi[0]) {
                    let pt = [x, y, z];
                    let e = err(pt);
                    if (e, pt) < (best_e, best) {
                        best_e = e;
                        best = pt;
                    }
                    x += step;
                }
                y += step;
            }
            z += step;
        }
    }
    Some(best)
}

/// 阶段 2–3：岩芯柱编录单个深度切片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreSlice {
    /// 切片顶界 Y 坐标（含）。
    pub y_top: i64,
    /// 切片底界 Y 坐标（含）。
    pub y_bot: i64,
    /// 主导矿石短名。
    pub ore: String,
    /// 该深度切片对应的估算品位壳层。
    pub grade: GradeTier,
}

/// 生成从浅到深的确定性岩芯柱深度编录切片。
pub fn core_log_column(info: &VeinDepositInfo, steps: usize) -> Vec<CoreSlice> {
    let n = steps.clamp(1, 32);
    let (y_min, y_max) = info.depth_range;
    let span = (y_max - y_min).max(1);
    let mid = n / 2;
    (0..n)
        .map(|i| {
            let top = y_max - (span * i as i64) / n as i64;
            let bot = y_max - (span * (i as i64 + 1)) / n as i64;
            let dist = i.abs_diff(mid) as i64;
            let ratio_q10 = ((dist * 1024) / (mid.max(1) as i64)).clamp(0, 1024);
            let grade = estimate_grade_tier(ratio_q10, false);
            let ore = info
                .base
                .comp
                .get(i % info.base.comp.len().max(1))
                .map_or_else(|| info.base.main.clone(), |(k, _)| k.clone());
            CoreSlice {
                y_top: top,
                y_bot: bot.min(top),
                ore,
                grade,
            }
        })
        .collect()
}

/// 将 `VeinDepositInfo` 列表桥接为既有 `world_ore::scan` 所需的 `DepositInfo` 切片。
pub fn bridge_v2_to_deposits(infos: &[VeinDepositInfo]) -> Vec<DepositInfo> {
    infos.iter().map(|v| v.base.clone()).collect()
}
