//! 跨维度供料的账：胶囊装着货从打包器飞到拆包器，空胶囊再飞回来。
//!
//! 每秒走一次：先收到点的胶囊，再给还缺料的网发新的。每一步只动一个库网，动库网和换账一起成或一起不成，
//! 所以任何时候一批货只在一处：库网里，或某一颗胶囊里。

use std::collections::BTreeMap;

use mw_world::BlockPos;

use crate::capsule::{self, CAPSULES, LAUNCH_MS};

mod save;

/// 按登记键列的货；不同维度的编号各管各的，路上只认键。
pub type Named = Vec<(String, u64)>;

/// 收货的那头不在线时等多久才带着货返航，毫秒。
pub const PATIENCE_MS: u64 = 60_000;
/// 没有一种货能一次送齐时，凑够几件才发车。
pub const WORTH: u64 = 256;
/// 同时在路上的胶囊上限。
pub const MAX_TRIPS: usize = 256;

/// 一台打包器或拆包器的位置，连同它的维度。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stop {
    /// 维度标识。
    pub dim: String,
    /// 方块位置。
    pub pos: BlockPos,
}

/// 眼下接着库网、通着电的一台打包器或拆包器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Berth {
    /// 在哪。
    pub at: Stop,
    /// 是不是打包器。
    pub packer: bool,
    /// 频道。
    pub channel: u8,
    /// 库网代号：同一维度里代号相同就在同一张网。
    pub net: BlockPos,
    /// 打包器：这个维度算好了航线，来回都快一倍。
    pub routed: bool,
    /// 拆包器这张网缺什么。
    pub wants: Named,
}

/// 一颗在路上的胶囊。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trip {
    /// 从哪台打包器出来，也是空胶囊要回的地方。
    pub from: Stop,
    /// 送到哪台拆包器。
    pub to: Stop,
    /// 频道。
    pub channel: u8,
    /// [`CAPSULES`] 的下标。
    pub size: u8,
    /// 装着的货。
    pub goods: Named,
    /// 几时到，毫秒。
    pub due_ms: u64,
    /// 是不是在往回飞。
    pub back: bool,
}

/// 各维度的库网。
pub trait Yard {
    /// 全部在线的打包器和拆包器，按维度和位置排。
    fn berths(&mut self) -> Vec<Berth>;
    /// 打包器 `at` 那张网能往外给几件 `item`。
    fn spare(&mut self, at: &Stop, item: &str) -> u64;
    /// 在 `at` 那张网里取走 `take`、放进 `give`，同时把账换成 `next`；做不成时两边都不动。
    fn step(&mut self, at: &Stop, take: Named, give: Named, next: &Trips) -> bool;
    /// 告诉打包器 `at`：别处还等着这些货。没变就什么也不做；`now` 是眼下的账，不改。
    fn ask(&mut self, at: &Stop, goods: Named, now: &Trips);
}

/// 全部在路上的胶囊。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trips {
    trips: Vec<Trip>,
    /// 各打包器上次发车的时刻。只管节拍，不进存档。
    last: BTreeMap<Stop, u64>,
}

fn total(goods: &Named) -> u64 {
    goods.iter().map(|g| g.1).sum()
}

fn same_dim(trip: &Trip) -> bool {
    trip.from.dim == trip.to.dim
}

impl Trips {
    /// 在路上的胶囊，先发的在前。
    pub fn all(&self) -> &[Trip] {
        &self.trips
    }

    /// 走到 `now`，返回这一次送到了几颗。
    pub fn tick(&mut self, now: u64, yard: &mut dyn Yard) -> u32 {
        let mut berths = yard.berths();
        let (landed, moved) = self.land(now, &berths, yard);
        if moved {
            // 库网里多了东西，缺口要重新数，不然刚送到的又发一遍。
            berths = yard.berths();
        }
        self.launch(now, &berths, yard);
        landed
    }

    /// 收到点的胶囊。返回送到几颗、有没有动过库网。
    fn land(&mut self, now: u64, berths: &[Berth], yard: &mut dyn Yard) -> (u32, bool) {
        let (mut landed, mut moved) = (0, false);
        let mut i = 0;
        while i < self.trips.len() {
            let trip = &self.trips[i];
            let routed = (berths.iter()).any(|b| b.routed && b.at.dim == trip.from.dim);
            if trip.due_ms > now {
                i += 1;
                continue;
            }
            let mut next = self.clone();
            if trip.back {
                let mut give = trip.goods.clone();
                give.push((CAPSULES[usize::from(trip.size)].0.to_owned(), 1));
                next.trips.remove(i);
                let home = home(trip, berths);
                if home.is_some_and(|at| yard.step(at, Vec::new(), give, &next)) {
                    *self = next;
                    moved = true;
                    continue;
                }
            } else if berths.iter().any(|b| !b.packer && b.at == trip.to) {
                let turned = &mut next.trips[i];
                turned.back = true;
                turned.due_ms = now + capsule::trip_ms(same_dim(trip), routed, 0);
                let give = std::mem::take(&mut turned.goods);
                if yard.step(&trip.to, Vec::new(), give, &next) {
                    *self = next;
                    moved = true;
                    landed += 1;
                }
            } else if now >= trip.due_ms + PATIENCE_MS {
                // 收货的拆了或断了电：原样带回去。货一直在这颗胶囊里，这一步能从时刻重算出来，不必记账。
                let fly = capsule::trip_ms(same_dim(trip), routed, 0);
                let trip = &mut self.trips[i];
                (trip.back, trip.due_ms) = (true, now + fly);
            }
            i += 1;
        }
        (landed, moved)
    }

    /// 给缺料的网发车，并把送不出去的缺口告诉同频道的打包器。
    fn launch(&mut self, now: u64, berths: &[Berth], yard: &mut dyn Yard) {
        let mut asks: BTreeMap<&Stop, BTreeMap<String, u64>> = BTreeMap::new();
        let mut served: Vec<(&str, BlockPos, u8)> = Vec::new();
        for to in berths.iter().filter(|b| !b.packer) {
            // 一张网在同一频道接几台拆包器也只算一份缺口。
            let net = (to.at.dim.as_str(), to.net);
            if served.contains(&(net.0, net.1, to.channel)) {
                continue;
            }
            let mut wants = self.unsent(to, berths);
            if wants.is_empty() {
                continue;
            }
            served.push((net.0, net.1, to.channel));
            let mut from: Vec<&Berth> = (berths.iter())
                .filter(|b| b.packer && b.channel == to.channel)
                .filter(|b| (b.at.dim.as_str(), b.net) != net)
                .collect();
            // 同一维度的近，先用。
            from.sort_by_key(|b| b.at.dim != to.at.dim);
            for packer in &from {
                let rested = self
                    .last
                    .get(&packer.at)
                    .is_none_or(|t| now >= t + LAUNCH_MS);
                if rested && self.trips.len() < MAX_TRIPS {
                    self.send(now, packer, to, &mut wants, yard);
                }
            }
            for packer in from {
                let list = asks.entry(&packer.at).or_default();
                for (item, n) in &wants {
                    *list.entry(item.clone()).or_default() += n;
                }
            }
        }
        for packer in berths.iter().filter(|b| b.packer) {
            let list = asks.remove(&packer.at).unwrap_or_default();
            yard.ask(&packer.at, list.into_iter().collect(), self);
        }
    }

    /// `to` 这张网缺的，减去已经在往那里飞的。
    fn unsent(&self, to: &Berth, berths: &[Berth]) -> Named {
        let bound = |t: &&Trip| {
            let same = |b: &Berth| b.at == t.to && b.net == to.net;
            !t.back && t.to.dim == to.at.dim && berths.iter().any(same)
        };
        let mut wants = to.wants.clone();
        for (item, n) in self.trips.iter().filter(bound).flat_map(|t| &t.goods) {
            if let Some(want) = wants.iter_mut().find(|w| w.0 == *item) {
                want.1 = want.1.saturating_sub(*n);
            }
        }
        wants.retain(|w| w.1 > 0);
        wants
    }

    /// 试着从 `from` 往 `to` 发一颗，发成了就从 `wants` 里扣掉。
    fn send(&mut self, now: u64, from: &Berth, to: &Berth, wants: &mut Named, yard: &mut dyn Yard) {
        let have = CAPSULES.map(|(item, _)| yard.spare(&from.at, item));
        let ready: Vec<(u32, u64)> = (0u32..)
            .zip(wants.iter())
            .map(|(i, (item, n))| {
                // 要送的就是胶囊时，留一颗自己飞。
                let own = u64::from(CAPSULES.iter().any(|c| c.0 == item));
                (i, yard.spare(&from.at, item).saturating_sub(own).min(*n))
            })
            .collect();
        let Some(size) = capsule::pick(ready.iter().map(|r| r.1).sum(), have) else {
            return;
        };
        let packed = capsule::load(&ready, CAPSULES[size].1);
        let goods: Named = (packed.iter())
            .map(|&(i, n)| (wants[i as usize].0.clone(), n))
            .collect();
        let whole = packed.iter().any(|&(i, n)| n == wants[i as usize].1);
        if goods.is_empty() || !whole && total(&goods) < WORTH {
            return;
        }
        let mut next = self.clone();
        next.last.insert(from.at.clone(), now);
        let near = from.at.dim == to.at.dim;
        next.trips.push(Trip {
            from: from.at.clone(),
            to: to.at.clone(),
            channel: to.channel,
            size: size as u8,
            due_ms: now + capsule::trip_ms(near, from.routed, total(&goods)),
            goods: goods.clone(),
            back: false,
        });
        let mut take = goods;
        match take.iter_mut().find(|g| g.0 == CAPSULES[size].0) {
            Some(own) => own.1 += 1,
            None => take.push((CAPSULES[size].0.to_owned(), 1)),
        }
        if yard.step(&from.at, take, Vec::new(), &next) {
            *self = next;
            for (i, n) in packed {
                wants[i as usize].1 -= n;
            }
            wants.retain(|w| w.1 > 0);
        }
    }
}

/// 返航的胶囊落在哪：原来那台打包器，没了就找同一维度里同频道的，再没有就等着。
fn home<'a>(trip: &'a Trip, berths: &'a [Berth]) -> Option<&'a Stop> {
    let here = || (berths.iter()).filter(|b| b.packer && b.at.dim == trip.from.dim);
    let own = here().find(|b| b.at == trip.from);
    let own = own.or_else(|| here().find(|b| b.channel == trip.channel));
    own.map(|b| &b.at)
}
