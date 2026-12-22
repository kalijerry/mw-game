//! 正在乘坐的是哪种载具，给音效用。

use super::motion::Motion;
use crate::VoxelGame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ride {
    Boat,
    Cart,
    Mount,
}

impl VoxelGame {
    /// 正在乘坐的载具种类；没在乘坐时为 `None`。
    pub fn ride_kind(&self) -> Option<Ride> {
        Some(match self.vehicles.motions.get(&self.vehicles.riding?)? {
            Motion::Boat(_) => Ride::Boat,
            Motion::Cart(_) => Ride::Cart,
            Motion::Mount(_) => Ride::Mount,
        })
    }
}
