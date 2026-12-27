//! 传输节点的运行：抽取一包货放进管里，以及货到站时的落地。

use super::node::NodeCfg;
use super::node_flight::{travel_ms, Flight};
use super::node_pick::Pick;
use super::*;
use mw_logistics::belt::PACKET;
use mw_logistics::logistics_transfer_nodes::{interval_ms, BOOST_MAX};
use mw_logistics::{Blocked, Stack};

/// 取回节点把每个品种补到几件。
const FETCH_KEEP: u32 = 64;

pub(super) struct Dest {
    pub pos: BlockPos,
    pub store: Shared<dyn ItemStore>,
    pub allow: Vec<Vec<u32>>,
    pub cap: Option<u32>,
    pub path: Vec<(BlockPos, u8)>,
}

impl Dest {
    /// 一包从节点出发送到这里的在途货。
    pub(super) fn flight(&self, stack: Stack, at_ms: u64, kits: u8) -> Flight {
        Flight {
            dest: self.pos,
            stack,
            depart_ms: at_ms,
            arrive_ms: at_ms + travel_ms(&self.path, kits),
            path: self.path.iter().map(|&(p, _)| p).collect(),
        }
    }

    /// 目的地的收货顺序。
    pub(super) fn rank(&self) -> i8 {
        self.store.read().unwrap_or_else(|e| e.into_inner()).rank()
    }

    /// 这件物品还能送几件：不在名单里是 0，限量管按已有数量加上路上的算剩余。
    pub(super) fn room(&self, item: u32, on_the_way: u32) -> u32 {
        if self.allow.iter().any(|l| !l.contains(&item)) {
            return 0;
        }
        let Some(cap) = self.cap else { return u32::MAX };
        let held = self
            .store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .held(item)
            .unwrap_or(0);
        cap.saturating_sub(held.saturating_add(on_the_way))
    }
}

pub(super) struct NodeRun {
    pub(super) pos: BlockPos,
    /// 取回节点贴着的容器：有值时 `dests` 是供货方，货从它们抽出送到这里。
    pub(super) home: Option<BlockPos>,
    /// 一包货送给哪个目的地。
    pub(super) pick: Pick,
    pub(super) source: Shared<dyn ItemStore>,
    pub(super) dests: Vec<Dest>,
    pub(super) cfg: NodeCfg,
    pub(super) waiting: Option<Blocked>,
    /// 上一包到站时目的地没收完。只给堵塞提示用，不存档。
    pub(super) refused: bool,
    pub(super) flights: Vec<Flight>,
}

impl NodeRun {
    pub(super) fn on_the_way(&self, pos: BlockPos, item: u32) -> u32 {
        self.flights
            .iter()
            .filter(|f| f.dest == pos && f.stack.item == item)
            .map(|f| f.stack.count)
            .sum()
    }

    /// 取回节点抽一包：从第一个有货的供货方拿源箱里已有的品种，补到一组为止。
    fn fetch(&mut self, at_ms: u64, home: BlockPos) {
        let n = self.dests.len();
        let held = |i: u32| {
            let src = self.source.read().unwrap_or_else(|e| e.into_inner());
            src.held(i).unwrap_or(0)
        };
        let missing = |i: u32| match held(i) {
            0 => 0,
            h => FETCH_KEEP.saturating_sub(h.saturating_add(self.on_the_way(home, i))),
        };
        let mut found = None;
        for k in 0..n {
            let at = (self.cfg.ptr as usize + k) % n;
            let d = &self.dests[at];
            let wanted = |i: u32| missing(i) > 0 && d.allow.iter().all(|l| l.contains(&i));
            let mut store = d.store.write().unwrap_or_else(|e| e.into_inner());
            let Some(got) = store.take(PACKET, &wanted) else {
                continue;
            };
            let count = got.count.min(missing(got.item));
            if count < got.count {
                store.put_back(Stack {
                    count: got.count - count,
                    ..got
                });
            }
            let mut path: Vec<BlockPos> = d.path.iter().map(|&(p, _)| p).collect();
            path.reverse();
            let flight = Flight {
                dest: home,
                stack: Stack { count, ..got },
                depart_ms: at_ms,
                arrive_ms: at_ms + travel_ms(&d.path, self.cfg.kits),
                path,
            };
            found = Some((at, flight));
            break;
        }
        self.waiting = found.is_none().then_some(Blocked::SourceEmpty);
        if let Some((at, flight)) = found {
            self.flights.push(flight);
            self.cfg.ptr = ((at + 1) % n) as u32;
        }
    }

    /// 在 `at_ms` 抽一包，放进管里出发。
    pub(super) fn pull(&mut self, at_ms: u64) {
        if let Some(home) = self.home {
            return self.fetch(at_ms, home);
        }
        if self.sorted() {
            return self.pull_picked(at_ms);
        }
        let n = self.dests.len();
        if n == 0 {
            self.waiting = Some(Blocked::ReceiverFull);
            return;
        }
        let mut src = self.source.write().unwrap_or_else(|e| e.into_inner());
        let mut saw_cargo = false;
        for k in 0..n {
            let at = (self.cfg.ptr as usize + k) % n;
            let d = &self.dests[at];
            let Some(got) = src.take(PACKET, &|i| d.room(i, self.on_the_way(d.pos, i)) > 0) else {
                continue;
            };
            saw_cargo = true;
            let room = d.room(got.item, self.on_the_way(d.pos, got.item));
            let send = Stack {
                count: got.count.min(room),
                ..got
            };
            if send.count < got.count {
                src.put_back(Stack {
                    count: got.count - send.count,
                    ..got
                });
            }
            if send.count > 0 {
                let flight = d.flight(send, at_ms, self.cfg.kits);
                self.flights.push(flight);
                self.cfg.ptr = ((at + 1) % n) as u32;
                self.waiting = None;
                return;
            }
        }
        // 目的地全满时上面一件也不会抽，要看源里到底有没有货。
        self.waiting = Some(if saw_cargo || src.peek(&|_| true).is_some() {
            Blocked::ReceiverFull
        } else {
            Blocked::SourceEmpty
        });
    }

    /// 最早到站的一包（同时到站按先出发的）。
    pub(super) fn next_arrival(&self) -> Option<usize> {
        self.flights
            .iter()
            .enumerate()
            .min_by_key(|(i, f)| (f.arrive_ms, *i))
            .map(|(i, _)| i)
    }

    /// 一包到站：能收的进目的地，放不下的退回源箱，源箱也满就隔一个抽取间隔再试。
    pub(super) fn land(&mut self, idx: usize) {
        let f = self.flights.remove(idx);
        if self.home == Some(f.dest) {
            let took = self
                .source
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(f.stack);
            self.refused = took < f.stack.count;
            if self.refused {
                self.flights.push(Flight {
                    stack: Stack {
                        count: f.stack.count - took,
                        ..f.stack
                    },
                    arrive_ms: f.arrive_ms + interval_ms(self.cfg.kits.min(BOOST_MAX)),
                    ..f
                });
            }
            return;
        }
        let room = self.dests.iter().find(|d| d.pos == f.dest).map_or(0, |d| {
            d.room(f.stack.item, self.on_the_way(d.pos, f.stack.item))
        });
        let send = f.stack.count.min(room);
        let took = match self.dests.iter().find(|d| d.pos == f.dest) {
            Some(d) if send > 0 => d
                .store
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(Stack {
                    count: send,
                    ..f.stack
                }),
            _ => 0,
        };
        self.note_landing(f.dest, took, send);
        self.refused = took < f.stack.count;
        if self.refused {
            let rest = Stack {
                count: f.stack.count - took,
                ..f.stack
            };
            let back = self
                .source
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(rest);
            if back < rest.count {
                self.flights.push(Flight {
                    stack: Stack {
                        count: rest.count - back,
                        ..rest
                    },
                    arrive_ms: f.arrive_ms + interval_ms(self.cfg.kits.min(BOOST_MAX)),
                    ..f
                });
            }
        }
    }
}
