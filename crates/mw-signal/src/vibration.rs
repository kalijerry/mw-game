//! 振动无线感应规则：频率 1–15 定义、64 位安全的距离判定与布块/羊毛隔音射线检测。
//!
//! 全部几何计算均使用 `i128` 差值与有界步数，极端 `Coord` 下不溢出、不死循环。

use crate::Cell;

/// 振动传感器的默认感应半径（格）。
pub const VIBRATION_RADIUS: i64 = 8;
/// 共鸣晶块转发振动的最大跳数上限，防止成环或长链无限扩散。
pub const MAX_RESONANCE_HOPS: u8 = 8;
/// 单步允许处理的振动事件上限，防止高频振荡造成性能雪崩。
pub const MAX_VIBRATION_EVENTS_PER_STEP: usize = 64;

/// 规范化的振动事件种类，对应 1–15 频段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum VibrationKind {
    /// 脚步移动。
    Step = 1,
    /// 轻动或游泳。
    Flap = 2,
    /// 落地。
    Land = 3,
    /// 流体波动或溅水。
    Splash = 4,
    /// 容器开关或点击。
    Interact = 5,
    /// 弹射物命中。
    ProjectileHit = 6,
    /// 敲击或乐音。
    Note = 7,
    /// 门、活板门或栅栏门开合。
    DoorToggle = 8,
    /// 放置方块。
    PlaceBlock = 9,
    /// 破坏方块。
    BreakBlock = 10,
    /// 元件或触发器激活。
    Activate = 11,
    /// 铜灯、活塞等方块状态变化。
    BlockChange = 12,
    /// 倾倒流体。
    Pour = 13,
    /// 重击或传送。
    Heavy = 14,
    /// 爆炸或敲钟。
    BellOrBlast = 15,
}

impl VibrationKind {
    /// 对应的 1–15 振动频率。
    pub const fn frequency(self) -> u8 {
        self as u8
    }

    /// 由 1–15 频率还原事件种类，越界返回 `None`。
    pub const fn from_frequency(freq: u8) -> Option<Self> {
        Some(match freq {
            1 => Self::Step,
            2 => Self::Flap,
            3 => Self::Land,
            4 => Self::Splash,
            5 => Self::Interact,
            6 => Self::ProjectileHit,
            7 => Self::Note,
            8 => Self::DoorToggle,
            9 => Self::PlaceBlock,
            10 => Self::BreakBlock,
            11 => Self::Activate,
            12 => Self::BlockChange,
            13 => Self::Pour,
            14 => Self::Heavy,
            15 => Self::BellOrBlast,
            _ => return None,
        })
    }
}

/// 一条已发出的振动事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VibrationEvent {
    /// 振动源格。
    pub origin: Cell,
    /// 振动频率（1–15）。
    pub freq: u8,
    /// 已被共鸣晶块转发的跳数（0 为原始事件）。
    pub hops: u8,
}

/// 使用 `i128` 平方距离判断 `origin` 与 `sensor` 是否在 `radius` 格内。
pub fn within_vibration_radius(origin: Cell, sensor: Cell, radius: i64) -> bool {
    if radius < 0 {
        return false;
    }
    let dx = i128::from(origin[0]) - i128::from(sensor[0]);
    let dy = i128::from(origin[1]) - i128::from(sensor[1]);
    let dz = i128::from(origin[2]) - i128::from(sensor[2]);
    let r = i128::from(radius);
    let max_sq = r.saturating_mul(r);
    dx.abs() <= r && dy.abs() <= r && dz.abs() <= r && dx * dx + dy * dy + dz * dz <= max_sq
}

/// 判断振动频率 `freq` 是否能通过侧向选频 `side_filter`（0 表示不限频，1–15 表示精确匹配）。
pub const fn sensor_accepts(freq: u8, side_filter: u8) -> bool {
    freq >= 1 && freq <= 15 && (side_filter == 0 || side_filter == freq)
}

/// 使用有界整数超覆盖采样判断 `origin` 到 `sensor` 连线上是否被羊毛/布块隔音。
///
/// 忽略端点本身（传感器与振源所在格），仅检测严格位于线段内部的格子。
/// 超过安全步数上限直接视为已隔音，防止异常调用拖慢单步。
pub fn line_blocked_by_wool(origin: Cell, sensor: Cell, is_wool: impl Fn(Cell) -> bool) -> bool {
    if origin == sensor {
        return false;
    }
    let dx = i128::from(sensor[0]) - i128::from(origin[0]);
    let dy = i128::from(sensor[1]) - i128::from(origin[1]);
    let dz = i128::from(sensor[2]) - i128::from(origin[2]);
    let steps = dx.abs().max(dy.abs()).max(dz.abs());
    let max_steps = i128::from(VIBRATION_RADIUS) * 4 + 4;
    if steps > max_steps {
        return true;
    }
    // 沿主轴细分两倍采样，避免斜穿薄墙时漏格。
    let samples = steps * 2;
    let mut last = origin;
    for i in 1..samples {
        let px = origin[0]
            .wrapping_add(((dx * i * 2 + steps_sign(dx) * samples) / (samples * 2)) as i64);
        let py = origin[1]
            .wrapping_add(((dy * i * 2 + steps_sign(dy) * samples) / (samples * 2)) as i64);
        let pz = origin[2]
            .wrapping_add(((dz * i * 2 + steps_sign(dz) * samples) / (samples * 2)) as i64);
        let cell = [px, py, pz];
        if cell == origin || cell == sensor || cell == last {
            continue;
        }
        last = cell;
        if is_wool(cell) {
            return true;
        }
    }
    false
}

const fn steps_sign(v: i128) -> i128 {
    if v > 0 {
        1
    } else if v < 0 {
        -1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_handles_extreme_coords_without_overflow() {
        let far_a = [i64::MIN, 0, i64::MIN];
        let far_b = [i64::MAX, 0, i64::MAX];
        assert!(!within_vibration_radius(far_a, far_b, VIBRATION_RADIUS));
        let edge_a = [i64::MAX - 8, 10, -5];
        let edge_b = [i64::MAX, 10, -5];
        assert!(within_vibration_radius(edge_a, edge_b, VIBRATION_RADIUS));
        assert!(!within_vibration_radius(
            [i64::MAX - 9, 10, -5],
            edge_b,
            VIBRATION_RADIUS
        ));
    }

    #[test]
    fn wool_wall_blocks_straight_and_diagonal_rays() {
        assert!(line_blocked_by_wool([0, 0, 0], [6, 0, 0], |c| c == [3, 0, 0]));
        assert!(!line_blocked_by_wool([0, 0, 0], [6, 0, 0], |c| c == [3, 1, 0]));
        assert!(line_blocked_by_wool([0, 0, 0], [4, 0, 4], |c| c == [2, 0, 2]));
        assert!(!line_blocked_by_wool([0, 0, 0], [4, 0, 0], |c| c == [0, 0, 0]));
        assert!(line_blocked_by_wool([0, 0, 0], [100, 0, 0], |_| false));
    }

    #[test]
    fn tuned_filter_matches_expected_frequency() {
        assert!(sensor_accepts(5, 0));
        assert!(sensor_accepts(5, 5));
        assert!(!sensor_accepts(5, 6));
        assert!(!sensor_accepts(0, 0));
        assert!(!sensor_accepts(16, 0));
        assert_eq!(
            VibrationKind::from_frequency(15),
            Some(VibrationKind::BellOrBlast)
        );
        assert_eq!(VibrationKind::from_frequency(0), None);
    }
}
