//! `MWG1` 回复里的列车段：`数量 u8 · 每列 [机车 u8 · 节数 u8 · 各节 u8（车种加装货位）·
//! 线路格数 u8 · 首格坐标 · 之后逐格相对上一格的偏移 3×i8 · 车头 u32 · 尽头 u32 · 车速 u32]`，小端。

use crate::cells;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_factory_host::{Loco, TrainMark, Wagon};

/// 回复里最多带的列车数。
pub const MAX_TRAINS: usize = 32;
/// 一列最多带的节数。
const MAX_CARS: usize = 16;
/// 一列最多带的线路格数。
const MAX_TRAIL: usize = 80;
/// 装了货的标志位。
const LOADED: u8 = 0x80;
const MAX_ENTRY: usize = 2 + MAX_CARS + 1 + cells::BYTES + 3 * (MAX_TRAIL - 1) + 12;
pub(crate) const MAX_TRAIN_BYTES: usize = 1 + MAX_TRAINS * MAX_ENTRY;

/// 只留区块已授权的部分：车身有一格看不到就整列不给，前方线路在看不到处截断。
pub(crate) fn visible(
    mut mark: TrainMark,
    seen: impl Fn(&[Coord; 3]) -> bool,
) -> Option<TrainMark> {
    let body = (mark.head / 1000) as usize + 1;
    let open = mark.trail.iter().take_while(|c| seen(c)).count();
    if open < body {
        return None;
    }
    mark.trail.truncate(open);
    mark.stop = mark.stop.min((open as u64 - 1) * 1000).max(mark.head);
    Some(mark)
}

/// 编码为规范小端字节；超出上限的、线路不连续的列车丢掉。
pub fn encode_trains(trains: &[TrainMark]) -> Vec<u8> {
    let kept: Vec<Vec<u8>> = trains.iter().filter_map(entry).take(MAX_TRAINS).collect();
    let mut out = vec![kept.len() as u8];
    out.extend(kept.concat());
    out
}

fn entry(t: &TrainMark) -> Option<Vec<u8>> {
    let first = *t.trail.first()?;
    if t.cars.len() > MAX_CARS || t.trail.len() > MAX_TRAIL {
        return None;
    }
    let mut out = vec![t.loco as u8, t.cars.len() as u8];
    out.extend(
        t.cars
            .iter()
            .map(|&(w, full)| w as u8 | if full { LOADED } else { 0 }),
    );
    out.push(t.trail.len() as u8);
    cells::put(&mut out, first);
    for pair in t.trail.windows(2) {
        for (from, to) in pair[0].iter().zip(&pair[1]) {
            let step = i8::try_from(to.wrapping_sub(*from)).ok()?;
            out.push(step as u8);
        }
    }
    for n in [t.head, t.stop, t.speed] {
        out.extend(u32::try_from(n).ok()?.to_le_bytes());
    }
    Some(out)
}

fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, rest) = bytes.split_at_checked(n).context("truncated trains")?;
    *bytes = rest;
    Ok(head)
}

/// 解出列车段，返回它和后面剩下的字节；拒绝超量、截断和越界的值。
pub fn decode_trains(mut bytes: &[u8]) -> Result<(Vec<TrainMark>, &[u8])> {
    let r = &mut bytes;
    let n = usize::from(take(r, 1)?[0]);
    ensure!(n <= MAX_TRAINS, "too many trains");
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let head = take(r, 2)?;
        let loco = *Loco::ALL
            .get(usize::from(head[0]))
            .context("invalid loco")?;
        let count = usize::from(head[1]);
        ensure!(count <= MAX_CARS, "too many wagons");
        let cars = take(r, count)?.iter().map(|&b| {
            let wagon = Wagon::ALL.get(usize::from(b & !LOADED));
            Ok((*wagon.context("invalid wagon")?, b & LOADED != 0))
        });
        let cars = cars.collect::<Result<Vec<_>>>()?;
        let len = usize::from(take(r, 1)?[0]);
        ensure!((1..=MAX_TRAIL).contains(&len), "invalid trail");
        let mut at: [Coord; 3] = cells::only(take(r, cells::BYTES)?)?;
        let mut trail = vec![at];
        for step in take(r, 3 * (len - 1))?.chunks_exact(3) {
            for (v, &d) in at.iter_mut().zip(step) {
                *v = v
                    .checked_add(Coord::from(d as i8))
                    .context("trail leaves the world")?;
            }
            trail.push(at);
        }
        let mut word =
            || -> Result<u64> { Ok(u64::from(u32::from_le_bytes(take(r, 4)?.try_into()?))) };
        let (head, stop, speed) = (word()?, word()?, word()?);
        ensure!(
            head <= stop && stop <= len as u64 * 1000,
            "invalid position"
        );
        out.push(TrainMark {
            loco,
            cars,
            trail,
            head,
            stop,
            speed,
        });
    }
    Ok((out, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn train() -> TrainMark {
        TrainMark {
            loco: Loco::Diesel,
            cars: vec![(Wagon::Bulk, true), (Wagon::Long, false)],
            trail: (0..6)
                .map(|i| [i - 900, 62 + (i > 3) as Coord, 7])
                .collect(),
            head: 3500,
            stop: 5000,
            speed: 8000,
        }
    }

    #[test]
    fn trains_round_trip_and_bad_bytes_are_refused() {
        let mut bytes = encode_trains(&[train(), train()]);
        bytes.push(9);
        let (got, rest) = decode_trains(&bytes).unwrap();
        assert_eq!((got, rest), (vec![train(), train()], &[9u8][..]));
        for cut in [0, 3, bytes.len() - 4] {
            assert!(decode_trains(&bytes[..cut]).is_err());
        }
        let mut wrong = bytes.clone();
        wrong[1] = 3;
        assert!(decode_trains(&wrong).is_err());
        assert!(decode_trains(&[u8::MAX]).is_err());
    }

    #[test]
    fn unseen_track_is_cut_off_and_an_unseen_train_is_left_out() {
        let near = visible(train(), |c| c[0] < -895).unwrap();
        assert_eq!((near.trail.len(), near.stop), (5, 4000));
        assert!(visible(train(), |c| c[0] < -898).is_none());
    }
}
