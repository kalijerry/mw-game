//! 换代工位的试产，和改造前后的对比。
//!
//! 装进一座新换代工位，厂里所有换代工位一起重新试产，试产期间停着：一座一座换，每换一次都要重停；
//! 一次换完只停一回。别的工位照常生产。
//!
//! 对比按一分钟一段记整厂的出货、用电和废品，只留每轮出货最多的那一段：拆换时的半停产不算数。

use std::collections::BTreeSet;

use mw_world::{put_pos, take_pos, BlockPos};

/// 一次试产多少刻（两分钟游戏时间，暂定）。
pub(crate) const TRIAL_TICKS: u64 = 2400;
/// 对比用的一段记录有多长。
const WINDOW_TICKS: u64 = 1200;

/// 一分钟里整厂的账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rate {
    /// 出厂件数，流体按每百毫升一件。
    pub made: u64,
    /// 设备平均用电。
    pub power: u64,
    /// 废掉的件数。
    pub lost: u64,
}

/// 一间厂房的试产状态与对比记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Trial {
    /// 已经在场的换代工位。
    known: BTreeSet<BlockPos>,
    /// 还要试产多少刻。
    pub left: u64,
    /// 这轮改造之前出货最多的一分钟。
    pub before: Option<Rate>,
    /// 上次试产完以后出货最多的一分钟。
    pub usual: Option<Rate>,
    /// 当前这段的刻数、累计用电、起点的累计出货与废品；不入档。
    ticks: u64,
    power: u64,
    mark: (u64, u64),
}

impl Trial {
    /// 对一下在场的换代工位；有新的就开始试产。
    pub fn present(&mut self, now: BTreeSet<BlockPos>) {
        if now.difference(&self.known).next().is_some() {
            // 试产中又添一座，还算同一轮。
            if self.left == 0 {
                let shipped = self.usual.take().filter(|r| r.made > 0);
                self.before = shipped.or(self.before);
            }
            self.left = TRIAL_TICKS;
        }
        self.known = now;
    }

    /// 厂房能干活的一刻：记账并倒数。`shipped`、`lost` 是累计值。试产刚完返回 `true`。
    pub fn tick(&mut self, power: u64, shipped: u64, lost: u64) -> bool {
        if self.left > 0 {
            self.left -= 1;
            (self.ticks, self.power) = (0, 0);
            return self.left == 0;
        }
        if self.ticks == 0 {
            self.mark = (shipped, lost);
        }
        self.ticks += 1;
        self.power += power;
        if self.ticks >= WINDOW_TICKS {
            let rate = Rate {
                made: shipped.saturating_sub(self.mark.0),
                power: self.power / self.ticks,
                lost: lost.saturating_sub(self.mark.1),
            };
            // 一件没出也记：出货口堵了的话，对比里要看得到是 0。
            if self.usual.is_none_or(|r| rate.made > r.made) {
                self.usual = Some(rate);
            }
            (self.ticks, self.power) = (0, 0);
        }
        false
    }

    pub fn put(&self, out: &mut Vec<u8>) {
        out.extend((self.known.len() as u32).to_le_bytes());
        for &p in &self.known {
            put_pos(out, p);
        }
        out.extend(self.left.to_le_bytes());
        for rate in [self.before, self.usual] {
            out.push(u8::from(rate.is_some()));
            let r = rate.unwrap_or_default();
            for v in [r.made, r.power, r.lost] {
                out.extend(v.to_le_bytes());
            }
        }
    }

    pub fn take(bytes: &mut &[u8]) -> Option<Self> {
        fn number<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
            let (head, tail) = bytes.split_first_chunk::<N>()?;
            *bytes = tail;
            Some(*head)
        }
        let long = |b: &mut &[u8]| number(b).map(u64::from_le_bytes);
        let count = u32::from_le_bytes(number(bytes)?);
        let known = (0..count)
            .map(|_| take_pos(bytes).ok())
            .collect::<Option<_>>()?;
        let mut out = Trial {
            known,
            left: long(bytes)?,
            ..Trial::default()
        };
        for slot in [&mut out.before, &mut out.usual] {
            let [some] = number(bytes)?;
            let rate = Rate {
                made: long(bytes)?,
                power: long(bytes)?,
                lost: long(bytes)?,
            };
            *slot = (some == 1).then_some(rate);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: mw_world::Coord) -> BlockPos {
        BlockPos::new(x, 0, 0)
    }

    fn run(trial: &mut Trial, ticks: u64, per_tick: u64) -> bool {
        let mut done = false;
        for i in 0..ticks {
            done |= trial.tick(10, i * per_tick, 0);
        }
        done
    }

    #[test]
    fn a_minute_that_ships_nothing_is_still_reported_but_never_becomes_the_baseline() {
        let mut t = Trial::default();
        run(&mut t, WINDOW_TICKS, 2);
        let old = t.usual;
        t.present([at(1)].into());
        run(&mut t, TRIAL_TICKS + WINDOW_TICKS, 0);
        assert_eq!(t.usual.map(|r| r.made), Some(0));
        t.present([at(1), at(2)].into());
        assert_eq!(t.before, old);
    }

    #[test]
    fn every_new_station_restarts_the_trial_but_keeps_the_old_record() {
        let mut t = Trial::default();
        run(&mut t, WINDOW_TICKS, 2);
        let old = t.usual;
        t.present([at(1)].into());
        assert_eq!((t.left, t.before), (TRIAL_TICKS, old));
        run(&mut t, 100, 0);
        t.present([at(1), at(2)].into());
        assert_eq!((t.left, t.before), (TRIAL_TICKS, old));
        assert!(run(&mut t, TRIAL_TICKS, 0));
        t.present([at(1)].into());
        assert_eq!(t.left, 0, "拆掉一座不用重新试产");

        let mut bytes = Vec::new();
        t.put(&mut bytes);
        let mut rest = bytes.as_slice();
        assert_eq!(Trial::take(&mut rest), Some(t));
        assert!(rest.is_empty());
    }
}
