//! 铁轨：宿主给的只读视图、水平走向，以及相邻两段怎么接。

use mw_player::CellVec;

/// 铁轨只读视图。
pub trait RailView {
    /// 这一格是铁轨时返回它的种类。
    fn rail(&self, cell: CellVec) -> Option<Rail>;
}

/// 铁轨种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rail {
    /// 普通铁轨。
    Plain,
    /// 加速铁轨。
    Booster,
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
        const ALL: [Heading; 4] = [Heading::North, Heading::East, Heading::South, Heading::West];
        ALL[(self as usize + usize::from(quarters)) % 4]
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
