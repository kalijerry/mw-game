//! `MWG1` 回复里的导线段：`数量 u32 · 每跨 [挂点 3×坐标 · 另一端 3×坐标 · 断线 u8]`，小端。

use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_factory_host::WireMark;

use super::super::state::AuthorityState;
use crate::cells;

/// 回复里最多带多少跨。
pub const MAX_WIRES: usize = 256;
const ENTRY: usize = 2 * cells::BYTES + 1;
pub(crate) const MAX_WIRE_BYTES: usize = 4 + MAX_WIRES * ENTRY;

/// 只留挂点区块已授权给这名玩家的跨段。
pub(super) fn granted(
    st: &AuthorityState,
    ticket: &[u8; 32],
    mut marks: Vec<WireMark>,
) -> Vec<WireMark> {
    marks.retain(|m| {
        let chunk = super::super::command::chunk_of_block(&m.from);
        st.grants.authorize(ticket, chunk).is_some()
    });
    marks.truncate(MAX_WIRES);
    marks
}

/// 编码为规范小端字节，超出上限的部分丢掉。
pub(super) fn encode_wires(marks: &[WireMark]) -> Vec<u8> {
    let marks = &marks[..marks.len().min(MAX_WIRES)];
    let mut out = Vec::with_capacity(4 + marks.len() * ENTRY);
    out.extend((marks.len() as u32).to_le_bytes());
    for m in marks {
        out.extend(cells::bytes(m.from));
        out.extend(cells::bytes(m.to));
        out.push(u8::from(m.broken));
    }
    out
}

/// 解出导线段，返回它和后面剩下的字节；拒绝超量、截断和越界的值。
pub(super) fn decode_wires(bytes: &[u8]) -> Result<(Vec<WireMark>, &[u8])> {
    let (head, rest) = bytes.split_at_checked(4).context("truncated wires")?;
    let n = u32::from_le_bytes(head.try_into()?) as usize;
    ensure!(n <= MAX_WIRES, "too many wires");
    let (body, rest) = rest
        .split_at_checked(n * ENTRY)
        .context("truncated wires")?;
    let pos = |raw: &[u8]| -> Result<[Coord; 3]> { cells::only(raw) };
    let marks = body.chunks_exact(ENTRY).map(|raw| {
        let flag = raw[ENTRY - 1];
        ensure!(flag < 2, "invalid wire");
        Ok(WireMark {
            from: pos(&raw[..cells::BYTES])?,
            to: pos(&raw[cells::BYTES..2 * cells::BYTES])?,
            broken: flag == 1,
        })
    });
    Ok((marks.collect::<Result<_>>()?, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wires_round_trip_and_bad_bytes_are_refused() {
        let mark = WireMark {
            from: [1 << 40, 70, -3],
            to: [5, 64, 9],
            broken: true,
        };
        let mut bytes = encode_wires(&[mark]);
        bytes.push(7);
        let (got, rest) = decode_wires(&bytes).unwrap();
        assert_eq!((got, rest), (vec![mark], &[7u8][..]));
        for cut in 0..bytes.len() - 1 {
            assert!(decode_wires(&bytes[..cut]).is_err());
        }
        assert!(decode_wires(&u32::MAX.to_le_bytes()).is_err());
    }
}
