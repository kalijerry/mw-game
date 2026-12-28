//! 宿主要提供的只读世界，和推进时回报的事件。

use crate::gunnery::{ShellId, TurretId};
use crate::point::WorldPoint;
use crate::spec::Round;
use mw_armor::shell::ShellImpact;
use mw_coord::Coord;
use mw_motion::Pose;

/// 一艘船的编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HullId(pub u64);

/// 世界里一格对炮弹来说是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    /// 可以飞过。
    Air,
    /// 水面，炮弹落水。
    Water,
    /// 实心地形。
    Solid,
}

/// 只读的地形。
pub trait Terrain {
    /// 某个世界格是什么。
    fn medium(&self, cell: [Coord; 3]) -> Medium;
}

/// 只读的一艘船。
pub trait Hull {
    /// 编号。
    fn id(&self) -> HullId;
    /// 第 `step` 步开始时的姿态。同一步每次要给出同样的结果。
    fn pose(&self, step: u64) -> Pose;
    /// 实心格的包围盒 `(最小格, 最大格加一)`。
    fn bounds(&self) -> ([i32; 3], [i32; 3]);
    /// 某个局部格是否实心。
    fn solid(&self, cell: [i32; 3]) -> bool;
}

/// 推进中发生的事。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// 炮塔装填完毕。
    Loaded {
        /// 炮塔。
        turret: TurretId,
    },
    /// 打中一艘船。
    Hit {
        /// 炮弹。
        shell: ShellId,
        /// 被打中的船。
        hull: HullId,
        /// 被打中的局部格。
        cell: [i32; 3],
        /// 打进去的那个面的外法线；出膛即在格内时全为零。
        face: [i8; 3],
        /// 世界里的命中点。
        at: WorldPoint,
        /// 弹种。
        round: Round,
        /// 交给装甲规则的命中描述，船体局部坐标。
        impact: ShellImpact,
    },
    /// 打中地形。
    Ground {
        /// 炮弹。
        shell: ShellId,
        /// 被打中的格。
        cell: [Coord; 3],
        /// 命中点。
        at: WorldPoint,
        /// 弹种。
        round: Round,
    },
    /// 入水。穿甲弹还会在水里走一段，之后可能打中船体；高爆弹就此结束。
    Splash {
        /// 炮弹。
        shell: ShellId,
        /// 入水点。
        at: WorldPoint,
        /// 弹种。
        round: Round,
    },
    /// 穿甲弹在水里走完了射程。
    Sunk {
        /// 炮弹。
        shell: ShellId,
    },
    /// 飞行超时作废。
    Expired {
        /// 炮弹。
        shell: ShellId,
    },
}
