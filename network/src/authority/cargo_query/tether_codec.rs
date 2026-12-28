//! `MWG1` 回复里的缆绳段：`数量 u32 · 每个 [根部 3×坐标 · 总段数 u8 · 已放 u8 · 车数 u8 ·
//! 会车站数 u8 · 导电芯 u8 · 舱段数 u8 · 送舱段的车 u8 · 吊环梁的车 u8 · 单程毫秒 u32 · 在走 u8 · 每台车 [空 0／在途 1／带货下行 2 u8 · 已走毫秒 u32]]`，小端。

use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_factory_host::{TetherMark, MAX_CLIMBERS};

use crate::cells;

/// 回复里最多带多少根缆。
pub const MAX_TETHERS: usize = 16;
const POS: usize = cells::BYTES;
const CAR: usize = 1 + 4;
const HEAD: usize = 5 + 3 + 4 + 1;
const ENTRY: usize = POS + HEAD + MAX_CLIMBERS * CAR;
pub(crate) const MAX_TETHER_BYTES: usize = 4 + MAX_TETHERS * ENTRY;

/// 编码为规范小端字节，超出上限的部分丢掉。
pub fn encode_tethers(marks: &[TetherMark]) -> Vec<u8> {
    let marks = &marks[..marks.len().min(MAX_TETHERS)];
    let mut out = Vec::with_capacity(4 + marks.len() * ENTRY);
    out.extend((marks.len() as u32).to_le_bytes());
    for m in marks {
        out.extend(cells::bytes(m.base));
        out.extend([m.segments, m.lowered, m.climbers, m.stations]);
        out.push(u8::from(m.core));
        out.extend([m.dock, m.sections, m.girders]);
        out.extend(m.total_ms.to_le_bytes());
        out.push(u8::from(m.moving));
        for (n, car) in m.cars.into_iter().enumerate() {
            out.push(car.map_or(0, |_| 1 + (m.down >> n & 1)));

            out.extend(car.unwrap_or(0).to_le_bytes());
        }
    }
    out
}

/// 解出缆绳段，返回它和后面剩下的字节；拒绝超量、截断和越界的值。
pub fn decode_tethers(bytes: &[u8]) -> Result<(Vec<TetherMark>, &[u8])> {
    let (head, rest) = bytes.split_at_checked(4).context("truncated tethers")?;
    let n = u32::from_le_bytes(head.try_into()?) as usize;
    ensure!(n <= MAX_TETHERS, "too many tethers");
    let (body, rest) = rest
        .split_at_checked(n * ENTRY)
        .context("truncated tethers")?;
    let marks = body.chunks_exact(ENTRY).map(|raw| {
        let tail = &raw[POS..];
        let total_ms = u32::from_le_bytes(tail[8..12].try_into()?);
        let (climbers, stations) = (tail[2], tail[3]);
        ensure!(
            tail[1] <= tail[0]
                && usize::from(climbers) <= MAX_CLIMBERS
                && usize::from(stations) < MAX_CLIMBERS
                && tail[4] < 2
                && tail[5] <= mw_factory_host::DOCK_SECTIONS
                && tail[12] < 2,
            "invalid tether"
        );
        let mut cars = [None; MAX_CLIMBERS];
        let mut down = 0;
        for (n, raw) in tail[HEAD..].chunks_exact(CAR).enumerate() {
            let gone = u32::from_le_bytes(raw[1..].try_into()?);
            ensure!(
                raw[0] < 3 && gone <= total_ms.saturating_mul(2),
                "invalid tether car"
            );
            cars[n] = (raw[0] > 0).then_some(gone);
            down |= u8::from(raw[0] == 2) << n;
        }
        Ok(TetherMark {
            base: cells::only(&raw[..POS])?,
            segments: tail[0],
            lowered: tail[1],
            climbers,
            stations,
            core: tail[4] == 1,
            dock: tail[5],
            sections: tail[6],
            girders: tail[7],
            total_ms,
            cars,
            down,
            moving: tail[12] == 1,
        })
    });
    Ok((marks.collect::<Result<_>>()?, rest))
}

/// 缆比订阅范围高得多：按缆上和玩家同高的格子判能不能看见，在缆顶也看得见。
pub(super) fn visible_cell(mark: &TetherMark, center: [Coord; 3]) -> [Coord; 3] {
    let [x, y, z] = mark.base;
    [x, center[1].clamp(y, y + mark.cable()[1] as Coord), z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tethers_round_trip_and_bad_bytes_are_refused() {
        let mark = TetherMark {
            base: [-700, 65, 9],
            segments: 38,
            lowered: 38,
            climbers: 2,
            stations: 1,
            core: true,
            dock: 3,
            sections: 0b10,
            girders: 0b01,
            total_ms: 2_280_000,
            cars: [Some(3_000_000), Some(0), None],
            down: 0b01,
            moving: true,
        };
        let mut bytes = encode_tethers(&[mark]);
        bytes.push(7);
        let (got, rest) = decode_tethers(&bytes).unwrap();
        assert_eq!((got, rest), (vec![mark], &[7u8][..]));
        for cut in [2, 20, bytes.len() - 3] {
            assert!(decode_tethers(&bytes[..cut]).is_err());
        }
        assert!(decode_tethers(&u32::MAX.to_le_bytes()).is_err());
        // 缆下面、半中间、顶上面看过来，判的都是缆上最近的那一高度。
        for (up, seen) in [(-10, 0), (20, 20), (9_000, 608)] {
            let y = mark.base[1] + seen;
            assert_eq!(visible_cell(&mark, [0, mark.base[1] + up, 0])[1], y);
        }
    }
}
