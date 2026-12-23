//! 协议与日志里的世界坐标：三个定长小端分量，宽度随 [`Coord`]。
//!
//! 请求和回执大多按固定位置切字节，所以用定长而不用变长编码。

use anyhow::{Context, Result};
use mw_coord::Coord;

/// 一个坐标占的字节数。
pub(crate) const BYTES: usize = 3 * mw_coord::LEN;

/// 编成定长字节。
pub(crate) fn bytes(cell: [Coord; 3]) -> [u8; BYTES] {
    let mut out = [0; BYTES];
    for (part, v) in out.chunks_exact_mut(mw_coord::LEN).zip(cell) {
        part.copy_from_slice(&v.to_le_bytes());
    }
    out
}

/// 接在 `out` 末尾。
pub(crate) fn put(out: &mut Vec<u8>, cell: [Coord; 3]) {
    mw_coord::put_fixed(out, cell);
}

/// 读开头的坐标，返回它和剩下的字节；不够长时报错。
pub(crate) fn split(input: &[u8]) -> Result<([Coord; 3], &[u8])> {
    let cell = mw_coord::fixed_at(input, 0).context("truncated position")?;
    Ok((cell, &input[BYTES..]))
}

/// 恰好是一个坐标的字节；多一个或少一个都报错。
pub(crate) fn only(input: &[u8]) -> Result<[Coord; 3]> {
    let (cell, rest) = split(input)?;
    anyhow::ensure!(rest.is_empty(), "trailing bytes after position");
    Ok(cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_round_trip_and_wrong_lengths_are_rejected() {
        let cell = [-5, Coord::MAX, Coord::MIN];
        let mut raw = bytes(cell).to_vec();
        assert_eq!(only(&raw).unwrap(), cell);
        assert!(only(&raw[1..]).is_err());
        raw.push(7);
        assert_eq!(split(&raw).unwrap(), (cell, &[7u8][..]));
        assert!(only(&raw).is_err());
        let mut again = Vec::new();
        put(&mut again, cell);
        assert_eq!(again, bytes(cell));
    }
}
