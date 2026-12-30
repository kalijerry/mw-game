//! 浮漂确定性物理、水面浮沉偏移、咬钩前向浮漂汇聚的水花轨迹与钓线垂弧。
//! 全程使用 64 位 [`Coord`] 毫米坐标与纯整数/相对 `f64` 运算，大坐标下不丢毫米精度。

use mw_world::{BlockPos, Coord};

/// 抛竿初速度（毫米每秒）。
pub const CAST_SPEED_MM_S: i64 = 10_500;
/// 空气中重力加速度（毫米每平方秒）。
pub const GRAVITY_MM_S2: i64 = 9_800;
/// 抛竿最大水平/空间距离（毫米），超出则自动收竿。
pub const MAX_BOBBER_RANGE_MM: i64 = 32_000;
/// 咬钩前水花轨迹开始向浮漂汇聚的提前量（毫秒）。
pub const TRAIL_LEAD_MS: u64 = 1_800;
/// 水花轨迹起始点距浮漂的水平距离（毫米）。
pub const TRAIL_START_RADIUS_MM: f64 = 2_200.0;
/// 单步物理推进上限（毫秒），防止卡顿后一次穿墙。
const MAX_SUBSTEP_MS: u64 = 50;

/// 浮漂当前所处阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BobberState {
    /// 抛物线飞行中。
    Flying = 0,
    /// 已落水漂浮等待咬钩。
    Floating = 1,
    /// 咬钩前水花轨迹向浮漂汇聚。
    Trail = 2,
    /// 正在咬钩，浮漂猛沉。
    Biting = 3,
}

impl BobberState {
    /// 从单字节编码解码阶段，非法值返回 `None`。
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Flying),
            1 => Some(Self::Floating),
            2 => Some(Self::Trail),
            3 => Some(Self::Biting),
            _ => None,
        }
    }
}

/// 浮漂单步碰撞结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BobberHit {
    /// 仍在空气或水里正常运动。
    None,
    /// 首次撞入水面方块。
    Water(BlockPos),
    /// 撞到实心方块停住。
    Solid(BlockPos),
}

/// 抛出的浮漂运行时数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BobberCast {
    /// 当前浮漂毫米坐标。
    pub pos_mm: [Coord; 3],
    /// 当前速度（毫米每秒）。
    pub vel_mm_s: [i32; 3],
    /// 落水所在的水格坐标；飞行中为 `None`。
    pub water: Option<BlockPos>,
    /// 抛竿时刻（游戏毫秒）。
    pub cast_ms: u64,
    /// 本竿咬钩时刻（游戏毫秒）。
    pub bite_at_ms: u64,
    /// 决定水花轨迹来向角度的确定性种子。
    pub trail_seed: u64,
    /// 当前阶段。
    pub state: BobberState,
}

/// 按出手点毫米坐标与千分比方向向量（任意非零长度）抛出一枚浮漂。
pub fn launch_bobber(
    eye_mm: [Coord; 3],
    dir_milli: [i64; 3],
    now_ms: u64,
    roll: u64,
) -> BobberCast {
    let [dx, dy, dz] = dir_milli.map(|v| v as f64);
    let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0);
    let ux = dx / len;
    let uy = dy / len;
    let uz = dz / len;
    let start = [
        eye_mm[0].saturating_add((ux * 450.0).round() as Coord),
        eye_mm[1].saturating_add((uy * 350.0).round() as Coord),
        eye_mm[2].saturating_add((uz * 450.0).round() as Coord),
    ];
    let speed = CAST_SPEED_MM_S as f64;
    let vel_mm_s = [
        (ux * speed).round().clamp(-30_000.0, 30_000.0) as i32,
        ((uy * speed) + 1_600.0).round().clamp(-30_000.0, 30_000.0) as i32,
        (uz * speed).round().clamp(-30_000.0, 30_000.0) as i32,
    ];
    BobberCast {
        pos_mm: start,
        vel_mm_s,
        water: None,
        cast_ms: now_ms,
        bite_at_ms: now_ms,
        trail_seed: roll,
        state: BobberState::Flying,
    }
}

/// 推进飞行中的浮漂 `dt_ms` 毫秒，返回更新后的位置、速度与首次命中结果。
pub fn step_bobber(
    mut pos_mm: [Coord; 3],
    mut vel_mm_s: [i32; 3],
    dt_ms: u64,
    is_water: impl Fn(BlockPos) -> bool,
    is_solid: impl Fn(BlockPos) -> bool,
) -> ([Coord; 3], [i32; 3], BobberHit) {
    let mut left = dt_ms;
    while left > 0 {
        let step = left.min(MAX_SUBSTEP_MS);
        left -= step;
        let step_s = step as f64 / 1_000.0;
        // 空气阻尼（每秒约 6% 衰减）与重力。
        let vx = vel_mm_s[0] as f64 * (1.0 - 0.06 * step_s);
        let vz = vel_mm_s[2] as f64 * (1.0 - 0.06 * step_s);
        let vy = (vel_mm_s[1] as f64 - GRAVITY_MM_S2 as f64 * step_s) * (1.0 - 0.04 * step_s);
        let next = [
            pos_mm[0].saturating_add((vx * step_s).round() as Coord),
            pos_mm[1].saturating_add((vy * step_s).round() as Coord),
            pos_mm[2].saturating_add((vz * step_s).round() as Coord),
        ];
        let cell = BlockPos::new(
            next[0].div_euclid(1_000),
            next[1].div_euclid(1_000),
            next[2].div_euclid(1_000),
        );
        if is_water(cell) {
            let surface_y = cell.y.saturating_mul(1_000).saturating_add(900);
            return (
                [next[0], surface_y, next[2]],
                [0; 3],
                BobberHit::Water(cell),
            );
        }
        if is_solid(cell) {
            return (pos_mm, [0; 3], BobberHit::Solid(cell));
        }
        pos_mm = next;
        vel_mm_s = [
            vx.round().clamp(-30_000.0, 30_000.0) as i32,
            vy.round().clamp(-30_000.0, 30_000.0) as i32,
            vz.round().clamp(-30_000.0, 30_000.0) as i32,
        ];
    }
    (pos_mm, vel_mm_s, BobberHit::None)
}

/// 浮漂在水面渲染时的竖直浮沉偏移（毫米）。咬钩期间猛沉 `-180 mm` 并伴随高频颤动。
pub fn bobber_display_offset_mm(state: BobberState, now_ms: u64, bite_at_ms: u64) -> Coord {
    let phase = (now_ms % 6_283) as f64 / 1_000.0;
    match state {
        BobberState::Flying => 0,
        BobberState::Floating => (phase * 2.2).sin().mul_add(32.0, 0.0).round() as Coord,
        BobberState::Trail => {
            let ripple = (phase * 5.0).sin() * 44.0;
            ripple.round() as Coord
        }
        BobberState::Biting => {
            let elapsed = now_ms.saturating_sub(bite_at_ms);
            let dip = if elapsed < 260 {
                -(elapsed as f64 / 260.0) * 190.0
            } else {
                -190.0 + ((elapsed % 400) as f64 / 400.0 * std::f64::consts::TAU).sin() * 35.0
            };
            dip.round() as Coord
        }
    }
}

/// 咬钩前水花轨迹在 `progress_permille`（`0..=1000`）处逼近浮漂的世界毫米坐标。
pub fn trail_point_mm(
    bobber_mm: [Coord; 3],
    trail_seed: u64,
    progress_permille: u32,
) -> [Coord; 3] {
    let p = (progress_permille.min(1_000) as f64) / 1_000.0;
    let angle = ((trail_seed % 3_600) as f64 / 3_600.0) * std::f64::consts::TAU;
    let dist = TRAIL_START_RADIUS_MM * (1.0 - p);
    let sway = (p * 18.0).sin() * 140.0 * (1.0 - p);
    let (s, c) = angle.sin_cos();
    let dx = c * dist - s * sway;
    let dz = s * dist + c * sway;
    [
        bobber_mm[0].saturating_add(dx.round() as Coord),
        bobber_mm[1],
        bobber_mm[2].saturating_add(dz.round() as Coord),
    ]
}

/// 生成从杆尖到浮漂之间的垂弧钓线采样点（含首尾共 `segments + 1` 个点）。
/// 采用相对偏移计算，在极端 64 位坐标下保持毫米精度。
pub fn catenary_line_mm(
    from_mm: [Coord; 3],
    to_mm: [Coord; 3],
    segments: usize,
) -> Vec<[Coord; 3]> {
    let n = segments.clamp(1, 32);
    let rel = [
        (i128::from(to_mm[0]) - i128::from(from_mm[0])) as f64,
        (i128::from(to_mm[1]) - i128::from(from_mm[1])) as f64,
        (i128::from(to_mm[2]) - i128::from(from_mm[2])) as f64,
    ];
    let dist = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
    let sag = (dist * 0.14).clamp(120.0, 1_400.0);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let drop = 4.0 * sag * t * (1.0 - t);
            [
                from_mm[0].saturating_add((rel[0] * t).round() as Coord),
                from_mm[1].saturating_add((rel[1] * t - drop).round() as Coord),
                from_mm[2].saturating_add((rel[2] * t).round() as Coord),
            ]
        })
        .collect()
}
