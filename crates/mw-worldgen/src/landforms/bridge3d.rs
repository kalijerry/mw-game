//! 3D 天生石桥（跨度 18–44 格、净空 ≥ 10 格）生成与包络查询模块。
//!
//! 桥跨按中点归入 `CELL_BRIDGE = 128` 网格单元，两端锚入相邻喀斯特峰体实心岩内
//! 至少 4 格，使用 33 点纯整数二次贝塞尔采样与扁椭圆截面实体化，并向
//! [`ColumnEnvelope::bridge_span`] 汇报桥体下/上缘。

use crate::access::{ChunkAccess, SIZE};
use crate::envelope::ColumnEnvelope;
use crate::hash::{below, hash2_versioned};
use crate::landforms::chunk_cell_range;
use crate::landforms::karst::{ledge_layer, tower_in_cell, tower_solid_at, KarstTower, CELL_KARST};
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::surface_ctx::SurfaceCtx;
mod bridge_in_cell_ops;
pub use bridge_in_cell_ops::apply;
pub use bridge_in_cell_ops::apply_bridge_envelope;
pub use bridge_in_cell_ops::bridge_in_cell;
pub use bridge_in_cell_ops::bridge_span_at;

const BRIDGE_VERSION: u32 = 2;
/// 桥跨网格单元边长。
pub const CELL_BRIDGE: i64 = 128;
/// 桥体相对所属网格单元边界的最大外扩半径。
pub const REACH_BRIDGE: i64 = 36;
const MIN_SPAN: i64 = 18;
const MAX_SPAN: i64 = 44;
const MAX_END_DIFF: i64 = 12;
const MIN_CLEARANCE: i64 = 10;
const MIN_ANCHOR_DEPTH: i64 = 4;
const CURVE_STEPS: i64 = 32;

/// `CELL_BRIDGE = 128` 邻峰端点配对盐值。
pub const SALT_BRIDGE_ANCHOR: u32 = 0xD18;
/// `arch_rise ∈ [6, 14]`、`r_mid ∈ [2, 4]`、`r_end` 参数盐值。
pub const SALT_BRIDGE_PARAM: u32 = 0xD19;
/// 3D 桥体表面 ±1 抖动盐值（间距 8，幅 100）。
pub const SALT_BRIDGE_WARP: u32 = 0xD1A;

/// 一座 3D 天生石桥的确定性几何描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bridge3D {
    /// 所属桥跨网格单元坐标 `(bcx, bcz)`（按中点归属）。
    pub cell: (i64, i64),
    /// 起点端点 `(x, y, z)`（锚入第一座峰体内部）。
    pub p0: (i64, i64, i64),
    /// 二次贝塞尔拱顶控制点 `(x, y, z)`。
    pub p1: (i64, i64, i64),
    /// 终点端点 `(x, y, z)`（锚入第二座峰体内部）。
    pub p2: (i64, i64, i64),
    /// 拱顶抬升高度（`6..=14`）。
    pub arch_rise: i64,
    /// 桥中截面水平半径（`2..=4`）。
    pub r_mid: i64,
    /// 桥端截面水平半径（`r_mid + 1..=6`）。
    pub r_end: i64,
    /// 水平跨度距离（`18..=44`）。
    pub span: i64,
    /// 桥下中心带最低净空高度（`>= 10`）。
    pub min_clearance: i64,
}

/// 构造 `version = 2` 的 3D 桥体表面抖动噪声层（间距 8，振幅 100）。
pub const fn warp_layer() -> Layer {
    Layer::new_versioned(BRIDGE_VERSION, SALT_BRIDGE_WARP, 8, 100)
}

const fn warp_delta(raw: i64) -> i64 {
    if raw > 55 {
        1
    } else if raw < -55 {
        -1
    } else {
        0
    }
}

/// 在 `t ∈ 0..=32` 处采样二次贝塞尔桥轴线位置与当前截面半径。
pub fn sample_axis(bridge: &Bridge3D, t: i64) -> ((i64, i64, i64), i64) {
    let u = CURVE_STEPS - t;
    let (w0, w1, w2) = (i128::from(u * u), i128::from(2 * u * t), i128::from(t * t));
    let mix = |a, b, c| {
        ((w0 * i128::from(a) + w1 * i128::from(b) + w2 * i128::from(c)).div_euclid(1024)) as i64
    };
    let pos = (
        mix(bridge.p0.0, bridge.p1.0, bridge.p2.0),
        mix(bridge.p0.1, bridge.p1.1, bridge.p2.1),
        mix(bridge.p0.2, bridge.p1.2, bridge.p2.2),
    );
    let dt = t - 16;
    let r = bridge.r_mid + (bridge.r_end - bridge.r_mid) * dt * dt / 256;
    (pos, r)
}

/// 计算单列 `(x, z)` 上无抖动桥体实体的 `(y_bot, y_top)` 跨度。
pub fn bridge_span_for_column(bridge: &Bridge3D, x: i64, z: i64) -> Option<(i64, i64)> {
    let (mut lo, mut hi) = (i64::MAX, i64::MIN);
    for t in 0..=CURVE_STEPS {
        let ((bx, by, bz), r) = sample_axis(bridge, t);
        let rhs = r * r * 4 - ((x - bx) * (x - bx) + (z - bz) * (z - bz)) * 2;
        if rhs >= 0 {
            let max_dy = (rhs / 4).isqrt();
            lo = lo.min(by - max_dy);
            hi = hi.max(by + max_dy);
        }
    }
    (lo <= hi).then_some((lo, hi))
}

/// 判断体素 `(x, y, z)` 是否属于桥体实体（抖动严格限制在垂直 `±1` 内）。
pub fn bridge_solid_at(bridge: &Bridge3D, x: i64, y: i64, z: i64, raw_warp: i64) -> bool {
    let w = warp_delta(raw_warp);
    for t in 0..=CURVE_STEPS {
        let ((bx, by, bz), r) = sample_axis(bridge, t);
        let rhs = r * r * 4 - ((x - bx) * (x - bx) + (z - bz) * (z - bz)) * 2;
        if rhs >= 0 {
            let base_dy = (rhs / 4).isqrt();
            let eff_dy = if (2..=30).contains(&t) {
                (base_dy + w).max(0)
            } else {
                base_dy
            };
            if (y - by).abs() <= eff_dy {
                return true;
            }
        }
    }
    false
}

fn pick_anchor_y(tower: &KarstTower, toward: (i64, i64), ledge: i64) -> Option<i64> {
    let (dx, dz) = (toward.0 - tower.cx, toward.1 - tower.cz);
    let len = (dx * dx + dz * dz).isqrt();
    if len == 0 {
        return None;
    }
    let start = (tower.base + tower.height - 4).min(tower.top() - 3);
    (tower.base + MIN_CLEARANCE + 2..=start).rev().find(|&y| {
        (0..MIN_ANCHOR_DEPTH).all(|k| {
            tower_solid_at(
                tower,
                tower.cx + dx * k / len,
                y,
                tower.cz + dz * k / len,
                ledge,
            )
        })
    })
}

fn try_pair(
    ctx: &SurfaceCtx,
    cell: (i64, i64),
    a: &KarstTower,
    b: &KarstTower,
    h_par: u64,
    ledge: &Layer,
) -> Option<Bridge3D> {
    let span = ((b.cx - a.cx).pow(2) + (b.cz - a.cz).pow(2)).isqrt();
    let (mx, mz) = ((a.cx + b.cx) / 2, (a.cz + b.cz) / 2);
    if !(MIN_SPAN..=MAX_SPAN).contains(&span)
        || (mx.div_euclid(CELL_BRIDGE), mz.div_euclid(CELL_BRIDGE)) != cell
        || ctx.exclusions.excludes_surface(mx, mz, REACH_BRIDGE)
    {
        return None;
    }
    let seed = ctx.gen.seed;
    let y0 = pick_anchor_y(a, (b.cx, b.cz), ledge.sample(seed, a.cx, a.cz))?;
    let y2 = pick_anchor_y(b, (a.cx, a.cz), ledge.sample(seed, b.cx, b.cz))?;
    if (y0 - y2).abs() > MAX_END_DIFF {
        return None;
    }
    let arch_rise = 6 + below(h_par, 9) as i64;
    let r_mid = 2 + below(h_par.rotate_left(16), 3) as i64;
    let r_end = (r_mid + 1 + below(h_par.rotate_left(24), 3) as i64).min(6);
    let p1 = (mx, (y0 + y2) / 2 + arch_rise, mz);
    let bridge = Bridge3D {
        cell,
        p0: (a.cx, y0, a.cz),
        p1,
        p2: (b.cx, y2, b.cz),
        arch_rise,
        r_mid,
        r_end,
        span,
        min_clearance: i64::MAX,
    };
    let (mut base_floor, mut min_clear) = (i64::MIN, i64::MAX);
    for t in 10..=22 {
        let ((bx, by, bz), r) = sample_axis(&bridge, t);
        let ground = ctx.gen.height.surface(seed, bx, bz);
        base_floor = base_floor.max(ground);
        if (12..=20).contains(&t) {
            min_clear = min_clear.min((by - r - 1) - ground);
        }
    }
    (p1.1 - base_floor >= MIN_CLEARANCE && min_clear >= MIN_CLEARANCE).then_some(Bridge3D {
        min_clearance: min_clear,
        ..bridge
    })
}
