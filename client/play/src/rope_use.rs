//! 锚绳道具与玩家摆荡交互层。
//!
//! 物理单摆与参考系约束在 `mw-player::rope` 与 `mw-physics::pendulum`，
//! 本模块负责锚绳道具状态、发射/收放/解绳动作判定、冷却限制、音效提示与视觉线段点列。

use mw_world::Coord;

/// 锚绳物品标识键。
pub const ROPE_ITEM: &str = "base:anchor_rope";
/// 最大发射射程（格）。
pub const ROPE_MAX_RANGE: f64 = 24.0;
/// 最小绳长（格）。
pub const ROPE_MIN_LENGTH: f64 = 1.5;
/// 发射冷却（游戏毫秒）。
pub const ROPE_COOLDOWN_MS: u64 = 250;

/// 锚绳按键动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RopeAction {
    /// 向瞄准点发射并尝试挂绳。
    Fire,
    /// 收短绳长（对应跳跃/上拉键）。
    ReelIn,
    /// 放长绳长（对应潜行/下降键）。
    ReelOut,
    /// 主动解除当前挂绳，保留世界线速度。
    Release,
}

/// 锚绳视听提示事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RopeCue {
    /// 发射命中并挂绳成功。
    FiredHit,
    /// 发射未命中有效实体表面。
    FiredMiss,
    /// 绳索进入张紧受力状态。
    TautStrain,
    /// 主动或被动解绳。
    Released,
    /// 目标超出最大射程。
    OutOfRange,
    /// 尚在发射冷却中。
    Cooldown,
}

/// 锚点位置（静止体素 64 位 `Coord` 或移动附着空间局部坐标）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RopeTarget {
    /// 静止世界实心格中心。
    WorldCell([Coord; 3]),
    /// 移动附着空间内的局部坐标。
    SpaceLocal {
        /// 附着空间编号。
        space_key: u32,
        /// 空间局部坐标（格）。
        local: [f64; 3],
    },
}

/// 锚绳视觉渲染线段。
#[derive(Clone, Debug, PartialEq)]
pub struct RopeVisual {
    /// 从锚点到玩家挂点的采样点列。
    pub points: Vec<[f64; 3]>,
    /// 当前是否张紧。
    pub taut: bool,
    /// 张紧强度（`0.0..=1.0`），可用于微弱抖动或颜色渐变。
    pub strain: f32,
}

/// 锚绳道具的客户端交互状态。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RopeTool {
    /// 上一次发射的游戏毫秒时刻。
    last_fire_ms: Option<u64>,
    /// 当前是否已挂载绳索。
    attached: bool,
    /// 上一步是否处于张紧状态（用于边沿触发张紧音效）。
    was_taut: bool,
    /// 当前绳长（格）。
    length: f64,
}

impl RopeTool {
    /// 新建未挂载的锚绳工具状态。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_fire_ms: None,
            attached: false,
            was_taut: false,
            length: 0.0,
        }
    }

    /// 是否已挂绳。
    #[must_use]
    pub const fn is_attached(&self) -> bool {
        self.attached
    }

    /// 当前绳长（格）。
    #[must_use]
    pub const fn length(&self) -> f64 {
        self.length
    }

    /// 尝试发射挂绳到 `target`，返回结果音效提示与初始绳长。
    pub fn try_fire(
        &mut self,
        now_ms: u64,
        player_pos: [f64; 3],
        hit: Option<([f64; 3], RopeTarget)>,
    ) -> (RopeCue, Option<(RopeTarget, f64)>) {
        if let Some(prev) = self.last_fire_ms {
            if now_ms.saturating_sub(prev) < ROPE_COOLDOWN_MS {
                return (RopeCue::Cooldown, None);
            }
        }
        self.last_fire_ms = Some(now_ms);
        let Some((anchor_pos, target)) = hit else {
            return (RopeCue::FiredMiss, None);
        };
        let dist = dist3(player_pos, anchor_pos);
        if !dist.is_finite() || dist > ROPE_MAX_RANGE {
            return (RopeCue::OutOfRange, None);
        }
        let len = dist.max(ROPE_MIN_LENGTH);
        self.attached = true;
        self.was_taut = dist >= len - 0.02;
        self.length = len;
        (RopeCue::FiredHit, Some((target, len)))
    }

    /// 同步物理层绳索状态，必要时产出张紧边沿或被动脱钩音效提示。
    pub fn sync_physics(&mut self, attached: bool, taut: bool, length: f64) -> Option<RopeCue> {
        let was_attached = self.attached;
        let was_taut = self.was_taut;
        self.attached = attached;
        self.was_taut = attached && taut;
        self.length = if attached { length } else { 0.0 };

        if was_attached && !attached {
            return Some(RopeCue::Released);
        }
        if attached && taut && !was_taut {
            return Some(RopeCue::TautStrain);
        }
        None
    }

    /// 主动解除挂绳。
    pub fn release(&mut self) -> Option<RopeCue> {
        if !self.attached {
            return None;
        }
        self.attached = false;
        self.was_taut = false;
        self.length = 0.0;
        Some(RopeCue::Released)
    }
}

/// 生成用于渲染的绳索折线点列；张紧时直线，松弛时带抛物线下垂弧度。
#[must_use]
pub fn build_rope_visual(
    anchor_pos: [f64; 3],
    attach_pos: [f64; 3],
    rope_length: f64,
    taut: bool,
    segments: usize,
) -> RopeVisual {
    let segs = segments.clamp(2, 32);
    let dist = dist3(anchor_pos, attach_pos);
    let slack = (rope_length - dist).max(0.0);
    let sag = if taut { 0.0 } else { (slack * 0.45).min(2.5) };
    let strain = if taut {
        1.0
    } else {
        (dist / rope_length.max(0.001)).clamp(0.0, 1.0) as f32
    };

    let mut points = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f64 / segs as f64;
        let drop = 4.0 * t * (1.0 - t) * sag;
        points.push([
            anchor_pos[0] + (attach_pos[0] - anchor_pos[0]) * t,
            anchor_pos[1] + (attach_pos[1] - anchor_pos[1]) * t - drop,
            anchor_pos[2] + (attach_pos[2] - anchor_pos[2]) * t,
        ]);
    }
    RopeVisual {
        points,
        taut,
        strain,
    }
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_cooldown_range_and_release_flow() {
        let mut tool = RopeTool::new();
        let target = RopeTarget::WorldCell([0, 12, 0]);
        let (cue, res) = tool.try_fire(1000, [0.0, 0.0, 0.0], Some(([0.0, 12.0, 0.0], target)));
        assert_eq!(cue, RopeCue::FiredHit);
        assert!(res.is_some());
        assert!(tool.is_attached());

        let (cd_cue, _) = tool.try_fire(1100, [0.0, 0.0, 0.0], Some(([0.0, 12.0, 0.0], target)));
        assert_eq!(cd_cue, RopeCue::Cooldown);

        let (far_cue, far_res) = tool.try_fire(
            1500,
            [0.0, 0.0, 0.0],
            Some(([0.0, 40.0, 0.0], RopeTarget::WorldCell([0, 40, 0]))),
        );
        assert_eq!(far_cue, RopeCue::OutOfRange);
        assert!(far_res.is_none());

        assert_eq!(tool.release(), Some(RopeCue::Released));
        assert!(!tool.is_attached());
        assert_eq!(tool.release(), None);
    }

    #[test]
    fn slack_rope_sags_and_taut_rope_is_straight() {
        let slack = build_rope_visual([0.0, 10.0, 0.0], [10.0, 10.0, 0.0], 14.0, false, 8);
        assert_eq!(slack.points.len(), 9);
        assert!(slack.points[4][1] < 10.0);

        let taut = build_rope_visual([0.0, 10.0, 0.0], [10.0, 10.0, 0.0], 10.0, true, 8);
        assert!((taut.points[4][1] - 10.0).abs() < 1e-6);
        assert_eq!(taut.strain, 1.0);
    }
}
