//! 门的四个方位。吊机和冷源车按方位摆，每个方位管环上相邻的三个扇区。

/// 门的一个方位，顺时针。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    /// 北。
    North,
    /// 东。
    East,
    /// 南。
    South,
    /// 西。
    West,
}

impl Side {
    /// 固定顺序。
    pub const ALL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

    /// 工装掩码里的比特位。
    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }

    /// 页面用的稳定键。
    pub fn key(self) -> &'static str {
        match self {
            Side::North => "warp_north",
            Side::East => "warp_east",
            Side::South => "warp_south",
            Side::West => "warp_west",
        }
    }
}
