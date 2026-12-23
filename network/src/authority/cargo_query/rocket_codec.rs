//! `MWG1` 回复里的火箭段：`数量 u32 · 每个 [动作 u8 · 型号 u8 · 坞和台各 3×坐标 ·
//! 全程毫秒 u32 · 已走毫秒 u32 · 在走 u8]`，小端。

use anyhow::{ensure, Context, Result};
use mw_factory_host::{RocketAct, RocketMark};

use crate::cells;

/// 回复里最多带多少个：火箭和转运车各算一个。
pub const MAX_ROCKETS: usize = 64;
const POS: usize = cells::BYTES;
const ENTRY: usize = 2 + 2 * POS + 4 + 4 + 1;
pub(crate) const MAX_ROCKET_BYTES: usize = 4 + MAX_ROCKETS * ENTRY;

/// 编码为规范小端字节，超出上限的部分丢掉。
pub fn encode_rockets(marks: &[RocketMark]) -> Vec<u8> {
    let marks = &marks[..marks.len().min(MAX_ROCKETS)];
    let mut out = Vec::with_capacity(4 + marks.len() * ENTRY);
    out.extend((marks.len() as u32).to_le_bytes());
    for m in marks {
        let act = RocketAct::ALL.iter().position(|a| *a == m.act);
        out.extend([act.unwrap_or(0) as u8, m.kind]);
        out.extend(cells::bytes(m.dock));
        out.extend(cells::bytes(m.pad));
        out.extend(m.total_ms.to_le_bytes());
        out.extend(m.gone_ms.min(m.total_ms).to_le_bytes());
        out.push(u8::from(m.moving));
    }
    out
}

/// 解出火箭段，返回它和后面剩下的字节；拒绝超量、截断和越界的值。
pub fn decode_rockets(bytes: &[u8]) -> Result<(Vec<RocketMark>, &[u8])> {
    let (head, rest) = bytes.split_at_checked(4).context("truncated rockets")?;
    let n = u32::from_le_bytes(head.try_into()?) as usize;
    ensure!(n <= MAX_ROCKETS, "too many rockets");
    let (body, rest) = rest
        .split_at_checked(n * ENTRY)
        .context("truncated rockets")?;
    let marks = body.chunks_exact(ENTRY).map(|raw| {
        let act = RocketAct::ALL.get(usize::from(raw[0]));
        let tail = &raw[2 + 2 * POS..];
        let total_ms = u32::from_le_bytes(tail[..4].try_into()?);
        let gone_ms = u32::from_le_bytes(tail[4..8].try_into()?);
        ensure!(gone_ms <= total_ms && tail[8] < 2, "invalid flight");
        Ok(RocketMark {
            act: *act.context("unknown rocket act")?,
            kind: raw[1],
            dock: cells::only(&raw[2..2 + POS])?,
            pad: cells::only(&raw[2 + POS..2 + 2 * POS])?,
            total_ms,
            gone_ms,
            moving: tail[8] == 1,
        })
    });
    Ok((marks.collect::<Result<_>>()?, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rockets_round_trip_and_bad_bytes_are_refused() {
        let up = RocketMark {
            act: RocketAct::Climb,
            kind: 2,
            dock: [-700, 64, 9],
            pad: [40, 70, -12],
            total_ms: 40_000,
            gone_ms: 1_250,
            moving: true,
        };
        let parked = RocketMark {
            act: RocketAct::Home,
            gone_ms: 40_000,
            moving: false,
            ..up
        };
        let mut bytes = encode_rockets(&[up, parked]);
        bytes.extend([7, 8]);
        let (got, rest) = decode_rockets(&bytes).unwrap();
        assert_eq!((got, rest), (vec![up, parked], &[7u8, 8][..]));
        for cut in [2, 20, bytes.len() - 3] {
            assert!(decode_rockets(&bytes[..cut]).is_err());
        }
        let mut wrong = bytes.clone();
        wrong[4] = 9;
        assert!(decode_rockets(&wrong).is_err());
        assert!(decode_rockets(&u32::MAX.to_le_bytes()).is_err());
    }
}
