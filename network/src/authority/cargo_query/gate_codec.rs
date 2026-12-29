//! `MWG1` 回复里的跃迁门工地轨道工装段：
//! `数量 u32 · 每个 [核心 3×坐标 · 标志 u8（1 冷源车，2 路上开动，4 到站作业）·
//! 原方位 u8 · 目标方位 u8 · 行程毫秒 u32 · 已走毫秒 u32]`，小端。

use crate::cells;
use anyhow::{ensure, Context, Result};
use mw_factory_host::{GateToolMark, Side};

/// 回复里最多带多少台离位工装。
pub const MAX_GATE_TOOLS: usize = 64;
const POS: usize = cells::BYTES;
const ENTRY: usize = POS + 3 + 4 + 4;
pub(crate) const MAX_GATE_BYTES: usize = 4 + MAX_GATE_TOOLS * ENTRY;

/// 编码为规范小端字节，超出上限的部分丢掉。
pub(super) fn encode_gate_tools(marks: &[GateToolMark]) -> Vec<u8> {
    let marks = &marks[..marks.len().min(MAX_GATE_TOOLS)];
    let mut out = Vec::with_capacity(4 + marks.len() * ENTRY);
    out.extend((marks.len() as u32).to_le_bytes());
    for m in marks {
        out.extend(cells::bytes(m.core));
        let flags = u8::from(m.chiller) | (u8::from(m.moving) << 1) | (u8::from(m.working) << 2);
        out.extend([flags, m.home as u8, m.side as u8]);
        out.extend(m.travel_ms.to_le_bytes());
        out.extend(m.gone_ms.min(m.travel_ms).to_le_bytes());
    }
    out
}

/// 解出跃迁门轨道工装段，返回它和后面剩下的字节；拒绝超量、截断和非法字段。
pub(super) fn decode_gate_tools(bytes: &[u8]) -> Result<(Vec<GateToolMark>, &[u8])> {
    let (head, rest) = bytes.split_at_checked(4).context("truncated gate tools")?;
    let n = u32::from_le_bytes(head.try_into()?) as usize;
    ensure!(n <= MAX_GATE_TOOLS, "too many gate tools");
    let (body, rest) = rest
        .split_at_checked(n * ENTRY)
        .context("truncated gate tools")?;
    let marks = body.chunks_exact(ENTRY).map(|raw| {
        let tail = &raw[POS..];
        let (flags, home_raw, side_raw) = (tail[0], tail[1], tail[2]);
        let travel_ms = u32::from_le_bytes(tail[3..7].try_into()?);
        let gone_ms = u32::from_le_bytes(tail[7..11].try_into()?);
        ensure!(
            flags < 8 && flags & 0b110 != 0b110,
            "invalid gate tool flags"
        );
        let home = *Side::ALL
            .get(usize::from(home_raw))
            .context("invalid gate tool home side")?;
        let side = *Side::ALL
            .get(usize::from(side_raw))
            .context("invalid gate tool target side")?;
        ensure!(
            home != side && travel_ms > 0 && gone_ms <= travel_ms,
            "invalid gate tool move"
        );
        Ok(GateToolMark {
            core: cells::only(&raw[..POS])?,
            chiller: flags & 1 != 0,
            home,
            side,
            travel_ms,
            gone_ms,
            moving: flags & 2 != 0,
            working: flags & 4 != 0,
        })
    });
    Ok((marks.collect::<Result<_>>()?, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_tools_round_trip_and_bad_bytes_are_refused() {
        let crane = GateToolMark {
            core: [1_i64 << 40, 64, -(1_i64 << 40)],
            chiller: false,
            home: Side::North,
            side: Side::East,
            travel_ms: 10_000,
            gone_ms: 4_500,
            moving: true,
            working: false,
        };
        let chiller = GateToolMark {
            chiller: true,
            home: Side::West,
            side: Side::East,
            travel_ms: 20_000,
            gone_ms: 20_000,
            moving: false,
            working: true,
            ..crane
        };
        let mut bytes = encode_gate_tools(&[crane, chiller]);
        bytes.extend([7, 8]);
        let (got, rest) = decode_gate_tools(&bytes).unwrap();
        assert_eq!((got, rest), (vec![crane, chiller], &[7u8, 8][..]));
        for cut in [2, 16, bytes.len() - 3] {
            assert!(decode_gate_tools(&bytes[..cut]).is_err());
        }
        assert!(decode_gate_tools(&u32::MAX.to_le_bytes()).is_err());
        let mut bad = encode_gate_tools(&[crane]);
        // moving 与 working 不能同时置位。
        bad[4 + POS] = 0b110;
        assert!(decode_gate_tools(&bad).is_err());
        let mut same = encode_gate_tools(&[crane]);
        same[4 + POS + 2] = Side::North as u8;
        assert!(decode_gate_tools(&same).is_err());
        let mut zero_travel = encode_gate_tools(&[crane]);
        zero_travel[4 + POS + 3..4 + POS + 7].copy_from_slice(&0u32.to_le_bytes());
        assert!(decode_gate_tools(&zero_travel).is_err());
        let mut bad_side = encode_gate_tools(&[crane]);
        bad_side[4 + POS + 1] = 4;
        assert!(decode_gate_tools(&bad_side).is_err());
        let mut over = encode_gate_tools(&[crane]);
        over[4 + POS + 7..4 + POS + 11].copy_from_slice(&10_001u32.to_le_bytes());
        assert!(decode_gate_tools(&over).is_err());
    }
}
