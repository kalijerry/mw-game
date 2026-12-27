//! 按游戏时间推进：列车在路上走，逐段占分区。

use std::collections::BTreeSet;

use crate::route;
use crate::site::Railway;
use crate::station::{Stall, StationIo};
use crate::track::{heading, Track};
use crate::train::{Phase, Train, UNIT};
use crate::{Pos, STATION_TICKS, TICK_MS};

/// 从车头所在格找路到目的地，把到下一处可停股道的分区占下。
pub(crate) fn reserve(track: &Track, train: &mut Train, held: &BTreeSet<u32>) -> Result<(), Stall> {
    let at = (train.head / UNIT) as usize;
    let from = train.path[at];
    let came = (at > 0).then(|| heading(train.path[at - 1], from));
    let Some(route) = route::find(track, from, train.goal, came, held) else {
        let open = route::find(track, from, train.goal, came, &BTreeSet::new());
        return Err(open.map_or(Stall::NoPath, |_| Stall::Signal));
    };
    let mine = track.block(from);
    let mut end = route.len() - 1;
    for i in 1..route.len() - 1 {
        let block = track.block(route[i]);
        let waits = block != mine && block.is_some_and(|b| track.has_siding(b));
        if waits && track.block(route[i + 1]) != block {
            end = i;
            break;
        }
    }
    let taken = |p: &Pos| {
        let block = track.block(*p);
        block != mine && block.is_some_and(|b| held.contains(&b))
    };
    if route[..=end].iter().any(taken) || end == 0 {
        return Err(Stall::Signal);
    }
    let tail = train.tail().min(at);
    let offset = train.head - tail as u64 * UNIT;
    train.path.truncate(at + 1);
    train.path.drain(..tail);
    train.path.extend_from_slice(&route[1..]);
    train.head = offset;
    train.reserved = at - tail + end;
    Ok(())
}

impl Railway {
    /// 除了 `skip` 那列车，别的车占着的分区。
    pub(crate) fn held(&self, skip: Option<Pos>) -> BTreeSet<u32> {
        let mut out = BTreeSet::new();
        for (&home, t) in &self.trains {
            if Some(home) == skip {
                continue;
            }
            let end = t.reserved.min(t.path.len() - 1);
            let cells = &t.path[t.tail().min(end)..=end];
            out.extend(cells.iter().filter_map(|&p| self.track.block(p)));
        }
        out
    }

    /// 走过 `ms` 毫秒游戏时间。
    pub fn advance(&mut self, ms: u64, io: &mut dyn StationIo) {
        self.rest += ms;
        self.track.settle();
        while self.rest >= TICK_MS {
            self.rest -= TICK_MS;
            self.clock += 1;
            if self.clock % STATION_TICKS == 0 {
                self.second(io);
            }
            self.roll();
        }
    }

    /// 每秒一次：车站装卸、发车，等信号的车再试一次。
    fn second(&mut self, io: &mut dyn StationIo) {
        let stations: Vec<Pos> = self.stations().collect();
        for &at in &stations {
            let line = self.stations[&at].line;
            let stall = if line == 0 {
                self.disband(at, io);
                Some(Stall::NoLine)
            } else if self.platform(at).is_none() {
                Some(Stall::NoTrack)
            } else if self.partner(at).is_none() {
                Some(match self.same_line(line).count() {
                    1 => Stall::NoPartner,
                    _ => Stall::LineTaken,
                })
            } else {
                self.assemble(at, io);
                self.home(at).is_none().then_some(Stall::NoTrain)
            };
            if let Some(s) = self.stations.get_mut(&at) {
                s.stall = stall;
            }
        }
        // 优先线路先占分区。
        let mut homes: Vec<Pos> = self.trains.keys().copied().collect();
        homes.sort_by_key(|&h| !self.express(h));
        for home in homes {
            let Some(partner) = self.partner(home) else {
                continue;
            };
            let train = &self.trains[&home];
            let stall = match train.phase {
                Phase::Dwell => self.dwell(home, io),
                Phase::Running if train.head >= train.reserved as u64 * UNIT => {
                    let held = self.held(Some(home));
                    let train = self.trains.get_mut(&home);
                    let (stall, met) = train.map_or((None, false), |t| {
                        let stall = reserve(&self.track, t, &held).err();
                        let met = t.halted && stall.is_none();
                        t.halted = stall == Some(Stall::Signal);
                        (stall, met)
                    });
                    if met {
                        self.note(home, crate::Event::Meet);
                    }
                    stall
                }
                Phase::Running => None,
            };
            if stall.is_some() {
                for at in [home, partner] {
                    if let Some(s) = self.stations.get_mut(&at) {
                        s.stall = stall;
                    }
                }
            }
        }
    }

    /// 走一刻。
    fn roll(&mut self) {
        let homes: Vec<Pos> = self.trains.keys().copied().collect();
        for home in homes {
            let Some(train) = self.trains.get_mut(&home) else {
                continue;
            };
            if train.phase != Phase::Running {
                continue;
            }
            let stop = train.reserved as u64 * UNIT;
            if train.head < stop {
                let at = (train.head / UNIT) as usize;
                let next = train.path[at + 1];
                let Some(rail) = self.track.get(next) else {
                    // 前面的轨被拆了：停在这一格，下一秒重新找路。
                    train.head = at as u64 * UNIT;
                    train.reserved = at;
                    continue;
                };
                let turning = at > 0
                    && heading(train.path[at - 1], train.path[at]) != heading(train.path[at], next);
                train.head = (train.head + train.pace(rail.bedded, turning)).min(stop);
                if train.head < stop {
                    continue;
                }
            }
            if train.path[train.reserved] == train.goal {
                train.phase = Phase::Dwell;
                train.away = !train.away;
                train.path = vec![train.goal];
                train.head = 0;
                train.reserved = 0;
                train.limit = 0;
                train.unloading = true;
                train.waited = 0;
                if !train.away {
                    self.next_stop(home);
                }
            }
        }
    }
}
