//! 就近节点和均衡节点怎么挑目的地。普通传输节点轮流送，只在有容器定了收货顺序时走这里。
//!
//! 就近节点按管路距离排好的顺序取第一个收得下的；均衡节点取这种物品最少的那个（库存加在途）。
//! 一件都没收下的目的地（机器进料已满、或根本不用这种料）记进 `shy`，先绕开它，
//! 这样就近节点能把溢出的货送给下一台，不会一直撞同一扇关着的门。每 [`RETRY_EVERY`] 包忘掉一次。

use super::node_run::NodeRun;
use super::*;
use mw_logistics::belt::PACKET;
use mw_logistics::conduit::Part;
use mw_logistics::{Blocked, Stack};

/// 送出这么多包以后，重新试一遍绕开过的目的地。
const RETRY_EVERY: u32 = 16;

/// 一个节点的分配方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Turns,
    Nearest,
    Even,
}

impl Pick {
    pub(super) fn of(part: Option<Part>) -> Self {
        match part {
            Some(Part::NearNode) => Pick::Nearest,
            Some(Part::EvenNode) => Pick::Even,
            _ => Pick::Turns,
        }
    }
}

impl NodeRun {
    /// 要不要挑目的地：就近、均衡节点总要挑，普通节点只在有容器定了收货顺序时挑。
    pub(super) fn sorted(&self) -> bool {
        self.pick != Pick::Turns || self.dests.iter().any(|d| d.rank() != 0)
    }

    /// 目的地里这件物品现有几件，加上在路上的。说不清库存的只算在路上的。
    fn stocked(&self, i: usize, item: u32) -> u32 {
        let d = &self.dests[i];
        let held = d.store.read().unwrap_or_else(|e| e.into_inner()).held(item);
        held.unwrap_or(0)
            .saturating_add(self.on_the_way(d.pos, item))
    }

    fn shy(&self, i: usize) -> bool {
        i < 64 && self.cfg.shy & (1 << i) != 0
    }

    /// 这件物品该送给谁：序号和还能收几件。`shy` 里的不考虑。
    fn choose(&self, item: u32) -> Option<(usize, u32)> {
        let open: Vec<(usize, u32, i8)> = (0..self.dests.len())
            .filter(|&i| !self.shy(i))
            .filter_map(|i| {
                let d = &self.dests[i];
                let room = d.room(item, self.on_the_way(d.pos, item));
                (room > 0).then(|| (i, room, d.rank()))
            })
            .collect();
        // 收货顺序高的先收，同级里再按节点自己的挑法。
        let top = open.iter().map(|o| o.2).max()?;
        let mut level = open.iter().filter(|o| o.2 == top);
        let found = match self.pick {
            // 同样少时取近的：`min_by_key` 保留先出现的那个。
            Pick::Even => level.min_by_key(|o| self.stocked(o.0, item)),
            Pick::Nearest => level.next(),
            // 轮流：按送出的包数在同级里依次取。
            Pick::Turns => {
                let n = level.clone().count();
                level.nth(self.cfg.ptr as usize % n)
            }
        };
        found.map(|&(i, room, _)| (i, room))
    }

    pub(super) fn pull_picked(&mut self, at_ms: u64) {
        if self.cfg.ptr % RETRY_EVERY == 0 {
            self.cfg.shy = 0;
        }
        let source = self.source.clone();
        let mut src = source.write().unwrap_or_else(|e| e.into_inner());
        let mut got = src.take(PACKET, &|i| self.choose(i).is_some());
        if got.is_none() && self.cfg.shy != 0 {
            // 能收的都绕开了：忘掉它们再看一遍。
            self.cfg.shy = 0;
            got = src.take(PACKET, &|i| self.choose(i).is_some());
        }
        let Some(got) = got else {
            self.waiting = Some(if src.peek(&|_| true).is_some() {
                Blocked::ReceiverFull
            } else {
                Blocked::SourceEmpty
            });
            return;
        };
        let Some((at, room)) = self.choose(got.item) else {
            src.put_back(got);
            return;
        };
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
        let flight = self.dests[at].flight(send, at_ms, self.cfg.kits);
        self.flights.push(flight);
        self.cfg.ptr = self.cfg.ptr.wrapping_add(1);
        self.waiting = None;
    }

    /// 一包到站以后记下目的地的脸色：一件没收就先绕开，收了就不再绕开。
    pub(super) fn note_landing(&mut self, dest: BlockPos, took: u32, sent: u32) {
        if !self.sorted() {
            return;
        }
        let Some(i) = self.dests.iter().position(|d| d.pos == dest) else {
            return;
        };
        if i >= 64 {
            return;
        }
        if took > 0 {
            self.cfg.shy &= !(1 << i);
        } else if sent > 0 {
            self.cfg.shy |= 1 << i;
        }
    }
}
