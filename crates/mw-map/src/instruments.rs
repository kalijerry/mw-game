//! 随身探索仪表纯计算规则：指南针、追溯指南针、昼夜时钟与望远镜平滑变焦。
//!
//! 本模块不读取墙钟或 IO；所有方向与角度均以 64 位 [`Coord`] 和弧度计算。

use mw_coord::Coord;
use std::f32::consts::{PI, TAU};

/// 物品附加数据键：持久地图编号（小端 `u64`，8 字节）。
pub const MAP_ID_KEY: &str = "map.id";
/// 物品附加数据键：指南针绑定的磁石维度标识（UTF-8）。
pub const COMPASS_DIM_KEY: &str = "compass.dim";
/// 物品附加数据键：指南针绑定的磁石坐标（三个小端 `i64`，24 字节）。
pub const COMPASS_POS_KEY: &str = "compass.pos";

/// 望远镜完全拉近时的视野缩放系数（约 70° → 10.5°）。
pub const SPYGLASS_FOV_SCALE: f32 = 0.15;
/// 望远镜焦距平滑响应速度（每秒指数逼近系数）。
pub const SPYGLASS_BLEND_SPEED: f32 = 9.0;

/// 编码地图编号到物品附加数据字节。
pub fn encode_map_id(id: u64) -> Vec<u8> {
    id.to_le_bytes().to_vec()
}

/// 从物品附加数据字节解码地图编号。
pub fn decode_map_id(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.try_into().ok()?))
}

/// 编码磁石目标坐标到物品附加数据字节。
pub fn encode_pos(pos: [Coord; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(24);
    for axis in pos {
        out.extend_from_slice(&axis.to_le_bytes());
    }
    out
}

/// 从物品附加数据字节解码磁石目标坐标。
pub fn decode_pos(bytes: &[u8]) -> Option<[Coord; 3]> {
    if bytes.len() != 24 {
        return None;
    }
    Some([
        i64::from_le_bytes(bytes[0..8].try_into().ok()?),
        i64::from_le_bytes(bytes[8..16].try_into().ok()?),
        i64::from_le_bytes(bytes[16..24].try_into().ok()?),
    ])
}

/// 计算指南针或追溯指南针指针相对屏幕正上方的旋转角（弧度，顺时针为正）。
///
/// 约定与俯视地图一致：北为 `-Z`（`yaw = 0`），东为 `+X`（`yaw = +PI/2`）。
/// 当没有目标（例如跨维度或尚未死亡）时，按 `spin_phase` 确定性地旋转失向。
pub fn needle_angle_rad(
    from_x: Coord,
    from_z: Coord,
    yaw_rad: f32,
    target: Option<(Coord, Coord)>,
    spin_phase: f32,
) -> f32 {
    let Some((tx, tz)) = target else {
        return (spin_phase * 2.1).sin() * 1.4 + spin_phase * 3.2;
    };
    let dx = (tx - from_x) as f64;
    let dz = (tz - from_z) as f64;
    if dx == 0.0 && dz == 0.0 {
        return 0.0;
    }
    let world_bearing = dx.atan2(-dz) as f32;
    (world_bearing - yaw_rad + PI).rem_euclid(TAU) - PI
}

/// 昼夜时钟表盘读数：指针角（正午指向正上）与太阳是否在地平线以上。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockPhase {
    /// 表盘指针旋转角（弧度）：0 午夜在底、0.25 日出在右、0.5 正午在顶、0.75 日落在左。
    pub angle_rad: f32,
    /// 一天中的位置（0..1）。
    pub day_fraction: f32,
    /// 是否处于白天（0.25..0.75）。
    pub is_day: bool,
}

/// 按昼夜分数（0 午夜，0.25 日出，0.5 正午，0.75 日落）计算时钟表盘相位。
pub fn clock_phase(day_fraction: f32) -> ClockPhase {
    let f = day_fraction.rem_euclid(1.0);
    ClockPhase {
        angle_rad: (f - 0.5) * TAU,
        day_fraction: f,
        is_day: (0.25..0.75).contains(&f),
    }
}

/// 望远镜平滑变焦状态。只影响渲染视野与遮罩透明度，绝不修改交互距离。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpyglassState {
    zoom: f32,
}

impl SpyglassState {
    /// 当前缩放混合比例（0 未启用，1 完全拉近）。
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// 是否处于可见放大状态（用于决定是否绘制圆形镜框遮罩）。
    pub fn active(&self) -> bool {
        self.zoom > 0.01
    }

    /// 推进平滑焦距插值；返回当前视野缩放系数（1.0..=[`SPYGLASS_FOV_SCALE`]）。
    pub fn step(&mut self, dt: f32, held: bool) -> f32 {
        let target = if held { 1.0 } else { 0.0 };
        let k = 1.0 - (-SPYGLASS_BLEND_SPEED * dt.max(0.0)).exp();
        self.zoom += (target - self.zoom) * k;
        if (target - self.zoom).abs() < 0.002 {
            self.zoom = target;
        }
        self.fov_scale()
    }

    /// 当前视野乘数，平滑插值于 `1.0` 与 [`SPYGLASS_FOV_SCALE`] 之间。
    pub fn fov_scale(&self) -> f32 {
        1.0 + (SPYGLASS_FOV_SCALE - 1.0) * self.zoom.clamp(0.0, 1.0)
    }
}
