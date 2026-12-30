//! 宿主每次决策时给出的情况。

use mw_gunnery::{Turret, TurretId, WorldPoint};
use mw_motion::Pose;

/// 一条船的受损概况，各项都在 0 到 1 之间。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Condition {
    /// 储备浮力损失了多少；接近 1 就要沉。
    pub flooding: f64,
    /// 还能开出多快，完好为 1。
    pub mobility: f64,
    /// 左舷受损程度。
    pub port: f64,
    /// 右舷受损程度。
    pub starboard: f64,
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            flooding: 0.0,
            mobility: 1.0,
            port: 0.0,
            starboard: 0.0,
        }
    }
}

/// 一座还能用的炮塔。打坏的炮塔不要列出。
#[derive(Clone, Copy, Debug)]
pub struct Gun {
    /// 编号。
    pub id: TurretId,
    /// 舰炮规则里这座炮塔的现状。
    pub turret: Turret,
    /// 弹药库里还有几发这档口径的穿甲弹。
    pub ap: u64,
    /// 高爆弹。
    pub he: u64,
}

/// 本舰。
#[derive(Clone, Copy, Debug)]
pub struct OwnShip<'a> {
    /// 姿态和速度。
    pub pose: Pose,
    /// 受损概况。
    pub condition: Condition,
    /// 能用的炮塔。
    pub guns: &'a [Gun],
}

/// 看得见的对手。
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// 姿态和速度。
    pub pose: Pose,
    /// 船体实心格的包围盒 `(最小格, 最大格加一)`，局部坐标。
    pub bounds: ([i32; 3], [i32; 3]),
}

impl Contact {
    /// 相对本舰原点的瞄准点。`height` 0 是船底，1 是顶。
    pub(crate) fn relative_point(&self, origin: [f64; 3], height: f64) -> [f64; 3] {
        let (low, high) = self.bounds;
        let mid = |a: usize| (f64::from(low[a]) + f64::from(high[a])) / 2.0;
        let y = f64::from(low[1]) + (f64::from(high[1]) - f64::from(low[1])) * height;
        // 先减掉两个世界原点，再加转过的局部偏移，避免远处瞄准点丢精度。
        let offset = self.pose.way_out([mid(0), y, mid(2)]);
        [0, 1, 2].map(|a| self.pose.at[a] - origin[a] + offset[a])
    }
}

/// 本舰一发弹的下落处。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    /// 世界里的落点。
    pub at: WorldPoint,
    /// 打中了对手。
    pub hit: bool,
}

/// 这一刻看到的一切。
#[derive(Clone, Copy, Debug)]
pub struct Sight<'a> {
    /// 游戏时间，和舰炮规则同一个起点。
    pub now_ms: u64,
    /// 本舰。
    pub own: OwnShip<'a>,
    /// 对手；看不见时为 `None`。
    pub target: Option<Contact>,
    /// 上次决策之后本舰弹的落点。
    pub falls: &'a [Fall],
}
