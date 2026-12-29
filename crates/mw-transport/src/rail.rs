//! 铁轨：宿主给的只读视图、水平走向、弯道连接与信号道岔路由。

use mw_coord::delta;
use mw_player::CellVec;

/// 铁轨只读视图。
pub trait RailView {
    /// 这一格是铁轨时返回它的种类。
    fn rail(&self, cell: CellVec) -> Option<Rail>;

    /// 信号控制道岔：从 `from` 方向驶入 `cell` 时优先转向哪一侧出口。
    /// 返回 `None` 表示无外部信号控制，按常规直行/弯道自动连接规则行驶。
    fn switch_heading(&self, _cell: CellVec, _from: Heading) -> Option<Heading> {
        None
    }
}

/// 铁轨种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rail {
    /// 普通铁轨。
    Plain,
    /// 通电的加速铁轨：给矿车提速。
    Booster,
    /// 断电的加速铁轨：强力刹车停住矿车。
    BoosterOff,
    /// 探测铁轨：矿车经过时由宿主输出信号。
    Detector,
    /// 激活铁轨：通电时由宿主弹下乘客、锁定漏斗矿车或引爆炸药矿车。
    Activator,
}

/// 水平走向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    /// -z。
    North,
    /// +x。
    East,
    /// +z。
    South,
    /// -x。
    West,
}

impl Heading {
    /// 全部四个水平走向，按顺时针排列。
    pub const ALL: [Heading; 4] = [Heading::North, Heading::East, Heading::South, Heading::West];

    /// 单位位移。
    pub fn step(self) -> CellVec {
        match self {
            Self::North => CellVec::NEG_Z,
            Self::East => CellVec::X,
            Self::South => CellVec::Z,
            Self::West => CellVec::NEG_X,
        }
    }

    /// 顺时针转 `quarters` 个直角。
    pub fn turned(self, quarters: u8) -> Self {
        Self::ALL[(self as usize + usize::from(quarters)) % 4]
    }

    /// 最接近视角朝向（`yaw = 0` 朝 -z）的走向。
    pub fn from_yaw(yaw: f32) -> Self {
        let q = (yaw / std::f32::consts::FRAC_PI_2).round() as i32;
        Self::North.turned(q.rem_euclid(4) as u8)
    }
}

/// 朝 `h` 的下一段铁轨：同层优先，其次高一格、低一格。
pub(crate) fn neighbor<R: RailView + ?Sized>(
    rails: &R,
    cell: CellVec,
    h: Heading,
) -> Option<CellVec> {
    [0, 1, -1]
        .into_iter()
        .map(|dy| cell + h.step() + CellVec::Y * dy)
        .find(|&c| rails.rail(c).is_some())
}

/// 列出 `cell` 四周可自动连接的铁轨方向及高差（-1、0、1）。
pub fn rail_connections<R: RailView + ?Sized>(rails: &R, cell: CellVec) -> Vec<(Heading, i32)> {
    Heading::ALL
        .into_iter()
        .filter_map(|h| neighbor(rails, cell, h).map(|c| (h, delta(c.y, cell.y))))
        .collect()
}

/// 信号控制道岔：根据是否通电在可用的非入口分支之间切换。
///
/// - 只有一条可用分支（常规弯道/直道）时始终自动连接该分支；
/// - 两条以上可用分支时，断电走默认第一分支（直行 > 右拐 > 左拐），通电切换至第二分支。
pub fn switch_exit<R: RailView + ?Sized>(
    rails: &R,
    cell: CellVec,
    from: Heading,
    powered: bool,
) -> Option<Heading> {
    let ahead = from.turned(2);
    let branches: Vec<Heading> = [ahead, ahead.turned(1), ahead.turned(3)]
        .into_iter()
        .filter(|&h| neighbor(rails, cell, h).is_some())
        .collect();
    if branches.is_empty() {
        return None;
    }
    if powered && branches.len() >= 2 {
        Some(branches[1])
    } else {
        Some(branches[0])
    }
}
