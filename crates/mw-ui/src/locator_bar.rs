//! 同维度玩家方位指示条的纯投影计算、色彩分配与隐匿判定。
//!
//! 仅做确定性浮点与整数计算，不依赖窗口、渲染后端、墙钟或网络状态；
//! 防 `NaN`、零向量与极端 `Coord` 差值溢出。

use std::f64::consts::FRAC_PI_2;

/// 方位条水平视野半角（弧度，`±90°` 线性映射到 `[-1.0, +1.0]`）。
pub const HALF_SPAN_RAD: f64 = FRAC_PI_2;
/// 触发上下高低箭头提示的竖直高度差阈值（格）。
pub const ELEV_THRESHOLD: f64 = 6.0;
/// 距离低于该值（格）且高度差也低于该值时视为同一点并跳过。
const MIN_EPS: f64 = 1e-3;
/// 单帧最多投影显示的玩家方位标记数。
pub const MAX_LOCATOR_MARKERS: usize = 64;

/// 稳定且高对比度的玩家标识色板（避免黑白灰与槽底混淆）。
const PALETTE: [[u8; 3]; 8] = [
    [94, 200, 248],
    [255, 196, 86],
    [122, 224, 146],
    [244, 126, 152],
    [186, 150, 255],
    [255, 148, 92],
    [98, 228, 214],
    [226, 232, 102],
];

/// 目标玩家相对本机的高低箭头指示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevArrow {
    /// 与本机近似同高。
    None,
    /// 高于本机超过 [`ELEV_THRESHOLD`]。
    Up,
    /// 低于本机超过 [`ELEV_THRESHOLD`]。
    Down,
}

/// 投影前的一名同维其他玩家采样。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocatorSample {
    /// 稳定联机玩家编号。
    pub id: u64,
    /// 脚底世界坐标（来自 64 位 `Coord` 或双精度位置）。
    pub pos: [f64; 3],
    /// 是否正在潜行。
    pub crouching: bool,
    /// 是否被隐身、佩戴头颅或服务端隐匿名单标记为隐藏。
    pub concealed: bool,
}

/// 投影后的一枚方位条标记。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocatorMarker {
    /// 稳定联机玩家编号。
    pub id: u64,
    /// 在方位条上的归一化水平位置（`-1.0` 左端，`0.0` 正前，`1.0` 右端）。
    pub norm_x: f32,
    /// 水平直线距离（格）。
    pub dist: f64,
    /// 高低提示箭头。
    pub elev: ElevArrow,
    /// 目标是否在视野半角（`±90°`）之外，渲染时可适度缩小或淡出提示转向。
    pub behind: bool,
    /// 建议半径比例（`0.55..=1.0`，越近越大）。
    pub scale: f32,
    /// 由 `id` 派生的稳定 RGB 标识色。
    pub color: [u8; 3],
}

/// 按玩家稳定编号派生高对比度标识色，保证双端互看配色一致。
#[must_use]
pub const fn player_color(id: u64) -> [u8; 3] {
    // splitmix 终混避免连续玩家号落到相近颜色。
    let mut z = id.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    PALETTE[(z as usize) % PALETTE.len()]
}

/// 判断头部装备键名是否属于会隐匿方位条的生物头颅/面具类物品。
#[must_use]
pub fn is_concealing_head_item(key: &str) -> bool {
    let bare = key.strip_prefix("base:").unwrap_or(key);
    let lower = bare.to_ascii_lowercase();
    lower.contains("skull")
        || lower.contains("mob_head")
        || lower.ends_with("_head")
        || lower == "head"
}

/// 将同维其他玩家采样投影到本机方位指示条坐标空间。
///
/// 潜行或被隐匿的玩家会被直接过滤；非有限数值与零向量安全跳过；极端坐标差使用 `hypot` 避免平方溢出。
#[must_use]
pub fn project_markers(
    viewer_pos: [f64; 3],
    viewer_yaw: f32,
    samples: &[LocatorSample],
) -> Vec<LocatorMarker> {
    if !viewer_yaw.is_finite() || !viewer_pos.iter().all(|v| v.is_finite()) {
        return Vec::new();
    }
    let yaw = f64::from(viewer_yaw);
    let (sin_y, cos_y) = yaw.sin_cos();
    let mut out = Vec::new();
    for s in samples {
        if s.crouching || s.concealed || !s.pos.iter().all(|v| v.is_finite()) {
            continue;
        }
        let dx = s.pos[0] - viewer_pos[0];
        let dy = s.pos[1] - viewer_pos[1];
        let dz = s.pos[2] - viewer_pos[2];
        if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
            continue;
        }
        let dist = dx.hypot(dz);
        if !dist.is_finite() {
            continue;
        }
        let elev = if dy >= ELEV_THRESHOLD {
            ElevArrow::Up
        } else if dy <= -ELEV_THRESHOLD {
            ElevArrow::Down
        } else {
            ElevArrow::None
        };
        if dist < MIN_EPS && elev == ElevArrow::None {
            continue;
        }
        let (norm_x, behind) = if dist < MIN_EPS {
            (0.0, false)
        } else {
            let ux = dx / dist;
            let uz = dz / dist;
            // 偏航 0 朝 -Z，右转 (+π/2) 朝 +X；forward=(sin, -cos), right=(cos, sin)。
            let fwd = ux * sin_y - uz * cos_y;
            let right = ux * cos_y + uz * sin_y;
            let angle = right.atan2(fwd);
            if !angle.is_finite() {
                continue;
            }
            let behind = angle.abs() > HALF_SPAN_RAD;
            let norm = (angle / HALF_SPAN_RAD).clamp(-1.0, 1.0) as f32;
            (norm, behind)
        };
        let scale = if behind {
            0.55
        } else {
            let far = (dist / 128.0).clamp(0.0, 1.0) as f32;
            1.0 - far * 0.4
        };
        out.push(LocatorMarker {
            id: s.id,
            norm_x,
            dist,
            elev,
            behind,
            scale,
            color: player_color(s.id),
        });
        if out.len() >= MAX_LOCATOR_MARKERS {
            break;
        }
    }
    // 远点先画，近点后画叠加在上层，避免被远点遮盖。
    out.sort_by(|a, b| b.dist.total_cmp(&a.dist));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u64, pos: [f64; 3], crouching: bool, concealed: bool) -> LocatorSample {
        LocatorSample {
            id,
            pos,
            crouching,
            concealed,
        }
    }

    #[test]
    fn bearings_follow_world_yaw_convention_and_hide_stealth_peers() {
        let samples = [
            sample(1, [0.0, 0.0, -20.0], false, false),
            sample(2, [20.0, 10.0, 0.0], false, false),
            sample(3, [-20.0, -10.0, 0.0], false, false),
            sample(4, [0.0, 0.0, 20.0], false, false),
            sample(5, [0.0, 0.0, -10.0], true, false),
            sample(6, [0.0, 0.0, -10.0], false, true),
        ];
        let markers = project_markers([0.0, 0.0, 0.0], 0.0, &samples);
        assert_eq!(markers.len(), 4);
        let by_id = |id| markers.iter().find(|m| m.id == id).copied().unwrap();
        assert!((by_id(1).norm_x - 0.0).abs() < 1e-5 && by_id(1).elev == ElevArrow::None);
        assert!((by_id(2).norm_x - 1.0).abs() < 1e-5 && by_id(2).elev == ElevArrow::Up);
        assert!((by_id(3).norm_x + 1.0).abs() < 1e-5 && by_id(3).elev == ElevArrow::Down);
        assert!(by_id(4).behind && by_id(4).norm_x.abs() == 1.0);
        assert!(markers.iter().all(|m| m.id != 5 && m.id != 6));
    }

    #[test]
    fn extreme_coords_zero_vectors_and_non_finite_values_stay_safe() {
        assert!(project_markers([f64::NAN, 0.0, 0.0], 0.0, &[]).is_empty());
        assert!(project_markers(
            [0.0; 3],
            f32::INFINITY,
            &[sample(1, [1.0, 0.0, 0.0], false, false)]
        )
        .is_empty());
        let samples = [
            sample(1, [0.0, 0.0, 0.0], false, false),
            sample(2, [0.0, 20.0, 0.0], false, false),
            sample(3, [f64::NAN, 0.0, 0.0], false, false),
            sample(4, [1e200, 0.0, -1e200], false, false),
        ];
        let markers = project_markers([0.0, 0.0, 0.0], 0.0, &samples);
        assert_eq!(markers.len(), 2);
        let above = markers.iter().find(|m| m.id == 2).unwrap();
        assert_eq!(above.norm_x, 0.0);
        assert_eq!(above.elev, ElevArrow::Up);
        let far = markers.iter().find(|m| m.id == 4).unwrap();
        assert!(far.norm_x.is_finite() && far.dist.is_finite());
    }

    #[test]
    fn head_item_check_distinguishes_skulls_from_helmets() {
        assert!(is_concealing_head_item("base:mob_head"));
        assert!(is_concealing_head_item("skeleton_skull"));
        assert!(is_concealing_head_item("base:crawler_head"));
        assert!(!is_concealing_head_item("base:iron_helmet"));
        assert!(!is_concealing_head_item("copper_helmet"));
    }
}
