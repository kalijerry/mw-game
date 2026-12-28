//! 一条线上有哪些车站、列车归谁、这一趟开往哪里，以及目的地收什么、要多少。
//!
//! 同号的车站最多 [`MAX_STOPS`] 座：放机车的那座是起点站，其余是目的地。空车停在起点站时，
//! 按轮换挑一座起点站现在有货可送的目的地；回到起点站后轮到下一座。

use mw_coord::{delta, gap_sq};

use crate::site::Railway;
use crate::station::{Equipment, StationIo, MAX_LINE, MAX_NEED};
use crate::stock::{Cargo, Loco, Wagon};
use crate::train::{Phase, Train};
use crate::Pos;

/// 一条线最多几座车站：一座起点站加四个目的地。
pub const MAX_STOPS: usize = 5;
/// 缺货量按件设；流体一件折这么多毫升。
const BUCKET: u64 = 1000;

impl Railway {
    /// 同号的全部车站，按坐标排序；超出上限的不算在线上。
    pub(crate) fn members(&self, line: u16) -> Vec<Pos> {
        self.same_line(line).take(MAX_STOPS).collect()
    }

    /// 同号的全部车站，按坐标排序。
    pub(crate) fn same_line(&self, line: u16) -> impl Iterator<Item = Pos> + '_ {
        self.stations
            .iter()
            .filter(move |(_, s)| line > 0 && s.line == line)
            .map(|(&p, _)| p)
    }

    /// `at` 现在对着哪座车站：起点站对着这一趟的目的地，目的地对着起点站；
    /// 还没有列车时是同线的另一座。
    pub fn partner(&self, at: Pos) -> Option<Pos> {
        let line = self.stations.get(&at)?.line;
        let members = self.members(line);
        if !members.contains(&at) {
            return None;
        }
        match members.iter().find(|p| self.trains.contains_key(*p)) {
            Some(&home) if home == at => Some(self.trains[&home].dest),
            Some(&home) => Some(home),
            None => members.into_iter().find(|&p| p != at),
        }
    }

    /// `at` 这条线的列车归哪座车站。
    pub(crate) fn home(&self, at: Pos) -> Option<Pos> {
        let line = self.stations.get(&at)?.line;
        let members = self.members(line);
        if !members.contains(&at) {
            return None;
        }
        members.into_iter().find(|p| self.trains.contains_key(p))
    }

    /// `home` 的线路上除它以外的车站，从 `from` 起轮一圈。
    pub(crate) fn destinations(&self, home: Pos, from: Pos) -> Vec<Pos> {
        let line = self.stations.get(&home).map_or(0, |s| s.line);
        let mut out = self.members(line);
        out.retain(|&p| p != home);
        let start = out.iter().position(|&p| p >= from).unwrap_or(0);
        out.rotate_left(start);
        out
    }

    /// 回到起点站：轮到下一座目的地。
    pub(crate) fn next_stop(&mut self, home: Pos) {
        let Some(train) = self.trains.get(&home) else {
            return;
        };
        let now = train.dest;
        let all = self.destinations(home, now);
        let next = all.iter().copied().find(|&p| p != now).unwrap_or(now);
        if let Some(train) = self.trains.get_mut(&home) {
            train.dest = next;
        }
    }

    /// 设线路号，0 是停用（停在起点站的空车退回出货一侧）。
    /// 号太大、不是车站、车在外面或车上有货时返回 `false`。
    pub fn set_line(&mut self, at: Pos, line: u16) -> bool {
        let Some(old) = self.stations.get(&at).map(|s| s.line) else {
            return false;
        };
        if line > MAX_LINE {
            return false;
        }
        if old == line {
            return true;
        }
        let home = self.home(at);
        if let Some((h, t)) = home.and_then(|h| self.trains.get(&h).map(|t| (h, t))) {
            let in_use = h == at || t.dest == at;
            if in_use && (t.phase == Phase::Running || t.away || t.loaded() > 0) {
                return false;
            }
        }
        if let Some(s) = self.stations.get_mut(&at) {
            s.line = line;
        }
        self.retarget();
        true
    }

    /// 车站增减或换号后，目的地不在线上的列车改到线上的另一座。
    pub(crate) fn retarget(&mut self) {
        let homes: Vec<Pos> = self.trains.keys().copied().collect();
        for home in homes {
            let dest = self.trains[&home].dest;
            let all = self.destinations(home, dest);
            if all.first().is_some_and(|&p| p != dest) {
                let first = all[0];
                if let Some(t) = self.trains.get_mut(&home) {
                    t.dest = first;
                }
            }
        }
    }

    /// `station` 这头收不收这种车。
    pub(crate) fn takes(&self, station: Pos, wagon: Wagon) -> bool {
        let takes = self.stations.get(&station).map_or(0, |s| s.takes);
        takes == 0 || Wagon::ALL.get(usize::from(takes) - 1) == Some(&wagon)
    }

    /// `station` 设了缺货量时，还要多少 `cargo`：减去出货一侧现有的和车上正运去的。
    pub(crate) fn wanted(
        &self,
        station: Pos,
        cargo: Cargo,
        train: &Train,
        io: &mut dyn StationIo,
    ) -> u64 {
        let need = self.stations.get(&station).map_or(0, |s| u64::from(s.need));
        if need == 0 {
            return u64::MAX;
        }
        let need = match cargo {
            Cargo::Item(_) => need,
            Cargo::Fluid(_) => need * BUCKET,
        };
        let coming: u64 = train.cars.iter().filter_map(|c| c.load.get(&cargo)).sum();
        need.saturating_sub(io.arrived(station, cargo) + coming)
    }

    /// 空车停在起点站时挑目的地：从轮到的那座起，第一座现在有货可送的。
    pub(crate) fn pick_destination(&mut self, home: Pos, io: &mut dyn StationIo) {
        let Some(train) = self.trains.get(&home) else {
            return;
        };
        if train.away || train.loaded() > 0 || train.cars.is_empty() {
            return;
        }
        let all = self.destinations(home, train.dest);
        if all.len() < 2 {
            return;
        }
        let rolling: Vec<Cargo> = Loco::ALL
            .iter()
            .map(|&l| self.loco_item(l))
            .chain(Wagon::ALL.iter().map(|&w| self.wagon_item(w)))
            .collect();
        let have = io.stock(home);
        let picked = all.into_iter().find(|&dest| {
            have.iter().any(|&(cargo, n)| {
                let wagon = match cargo {
                    Cargo::Fluid(_) => Wagon::Tank,
                    Cargo::Item(i) => io.class(i),
                };
                n > 0
                    && !rolling.contains(&cargo)
                    && train.cars.iter().any(|c| c.wagon == wagon)
                    && self.takes(dest, wagon)
                    && self.wanted(dest, cargo, train, io) > 0
            })
        });
        if let (Some(dest), Some(train)) = (picked, self.trains.get_mut(&home)) {
            train.dest = dest;
        }
    }

    /// 设这座车站收哪种车的货：0 全收，1 起是 [`Wagon::ALL`] 的序号。不是车站返回 `false`。
    pub fn set_takes(&mut self, at: Pos, takes: u8) -> bool {
        match self.stations.get_mut(&at) {
            Some(s) if usize::from(takes) <= Wagon::ALL.len() => {
                s.takes = takes;
                true
            }
            _ => false,
        }
    }

    /// 设缺货量（件）：出货一侧少于这个数才往这里送，0 是有货就送。
    pub fn set_need(&mut self, at: Pos, need: u16) -> bool {
        match self.stations.get_mut(&at) {
            Some(s) if need <= MAX_NEED => {
                s.need = need;
                true
            }
            _ => false,
        }
    }

    /// 能给长 `length` 格的线路供电的变电所够不够：每 256 格要一座，离线路 8 格以内。
    pub(crate) fn supplied(&self, path: &[Pos]) -> bool {
        let need = (path.len() as u64).div_ceil(256).max(1);
        let near = self.substations.iter().filter(|(s, &on)| {
            on && path
                .iter()
                .any(|p| crate::site::within(*p, **s, 8) && delta(p[1], s[1]).abs() <= 8)
        });
        near.count() as u64 >= need
    }

    /// `station` 名下各种设备的台数；设备归最近的车站。
    pub(crate) fn equipment_of(&self, station: Pos) -> [u32; 6] {
        let mut out = [0; 6];
        for (&at, kind) in &self.equipment {
            let far = |s: Pos| gap_sq(s[0], at[0]) + gap_sq(s[2], at[2]);
            let near = self.stations.keys().map(|&s| (far(s), s)).min();
            if near.is_some_and(|(_, s)| s == station && crate::site::within(s, at, REACH)) {
                out[Equipment::ALL.iter().position(|e| e == kind).unwrap_or(0)] += 1;
            }
        }
        out
    }
}

/// 装卸设备离车站最远多少格（水平）。
const REACH: i32 = 24;
