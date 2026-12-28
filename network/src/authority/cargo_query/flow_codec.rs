//! `MWG1` 回复里的流体管段：`数量 u32 · 每格 [格 · 标志 u8（1 有上游，2 有下游，4 在流）·
//! 上游? · 下游? · 颜色 u32]`，坐标同在途货段，全部小端。

use super::cargo_codec::Cur;
use crate::cells;
use anyhow::{ensure, Result};
use mw_factory_host::FluidMark;

/// 回复里最多的管格数。
pub(super) const MAX_FLOWS: usize = 1024;
const MAX_ENTRY: usize = 3 * cells::BYTES + 1 + 4;
pub(super) const MAX_FLOW_BYTES: usize = 4 + MAX_FLOWS * MAX_ENTRY;

pub(super) fn encode_flows(marks: &[FluidMark]) -> Vec<u8> {
    let marks = &marks[..marks.len().min(MAX_FLOWS)];
    let mut out = Vec::with_capacity(4 + marks.len() * MAX_ENTRY);
    out.extend_from_slice(&(marks.len() as u32).to_le_bytes());
    for m in marks {
        out.extend_from_slice(&cells::bytes(m.cell));
        let flags = u8::from(m.from.is_some())
            | (u8::from(m.to.is_some()) << 1)
            | (u8::from(m.flowing) << 2);
        out.push(flags);
        for side in [m.from, m.to].into_iter().flatten() {
            out.extend_from_slice(&cells::bytes(side));
        }
        out.extend_from_slice(&m.color.to_le_bytes());
    }
    out
}

/// 读出这一段，剩下的字节原样交回。
pub(super) fn decode_flows(bytes: &[u8]) -> Result<(Vec<FluidMark>, &[u8])> {
    let mut r = Cur(bytes);
    let n = u32::from_le_bytes(r.take(4)?.try_into()?) as usize;
    ensure!(n <= MAX_FLOWS, "too many fluid marks");
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let cell = r.pos()?;
        let flags = r.take(1)?[0];
        ensure!(flags < 8, "invalid fluid flags");
        let from = if flags & 1 != 0 { Some(r.pos()?) } else { None };
        let to = if flags & 2 != 0 { Some(r.pos()?) } else { None };
        out.push(FluidMark {
            cell,
            from,
            to,
            color: u32::from_le_bytes(r.take(4)?.try_into()?),
            flowing: flags & 4 != 0,
        });
    }
    Ok((out, r.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flows_survive_the_wire_and_leave_the_rest() {
        let mark = |flowing: bool| FluidMark {
            cell: [1, -2, 3],
            from: flowing.then_some([0, -2, 3]),
            to: Some([2, -2, 3]),
            color: 0x3f8cff,
            flowing,
        };
        let sent = [mark(true), mark(false)];
        let mut raw = encode_flows(&sent);
        raw.push(9);
        let (got, rest) = decode_flows(&raw).unwrap();
        assert_eq!(got, sent);
        assert_eq!(rest, [9]);
        assert!(decode_flows(&raw[..raw.len() - 3]).is_err());
    }
}
