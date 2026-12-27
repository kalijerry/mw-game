//! 拆件预拼：大件拆成几段运到现场，段越多，路上越好走，现场要的工位和时间越多。

use crate::Piece;

/// 一件最多拆几段。
pub const MAX_PARTS: u32 = 8;
/// 一道现场拼缝要的秒数。
pub const SECS_PER_JOINT: u64 = 240;

/// 拆开后的样子和现场要付的代价。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assembly {
    /// 每一段的尺寸和重量。
    pub part: Piece,
    pub parts: u32,
    /// 现场同时占的工位：摆放各段一个位置，再加一个拼装胎架。
    pub stations: u32,
    /// 拼缝总时间，秒。
    pub secs: u64,
}

/// 把 `piece` 沿长度方向拆成 `parts` 段。段数为零、超过 [`MAX_PARTS`] 或比长度还多时返回 `None`。
pub fn split(piece: Piece, parts: u32) -> Option<Assembly> {
    if parts == 0 || parts > MAX_PARTS || parts > piece.length {
        return None;
    }
    let joints = u64::from(parts - 1);
    Some(Assembly {
        part: Piece {
            length: piece.length.div_ceil(parts),
            tonnes: piece.tonnes.div_ceil(parts),
            ..piece
        },
        parts,
        stations: if parts == 1 { 1 } else { parts + 1 },
        secs: joints * SECS_PER_JOINT,
    })
}
