//! 由没满的电缆连成的一块块地方，和每块里还有电的电源。
//!
//! 充电时电缆只会满、不会再通，所以块只会一分为二。每次只搬小的那一半，
//! 每个节点至多搬对数次。

use super::compact::Branch;
use super::dispatch::Supply;
use super::NONE;
use std::ops::Range;

/// 下标 0 收所有电源，1 只收不烧燃料的。
type Ranks = [u32; 2];

/// 电源在自己那块的名单里的前后邻居，每种名单各记一份，都按次序从小到大。
#[derive(Clone, Copy)]
struct Seat {
    before: Ranks,
    after: Ranks,
    free: bool,
}

pub(super) struct Regions<'a> {
    branches: &'a [Branch],
    /// 节点上面那段电缆还没满。
    open: Vec<bool>,
    /// 节点在哪一块。
    of: Vec<u32>,
    /// 每块名单上的头一个。抽干的留在名单里，排到头上再丢。
    heads: Vec<Ranks>,
    seats: Vec<Seat>,
    /// 每个节点上头一个电源，和每个电源之后同一节点上的下一个，不分种类。
    local: Vec<u32>,
    next: Vec<u32>,
    /// 分块时用的两头，和要搬的电源，留着免得每次重新分配。
    sides: [Walk; 2],
    moved: Vec<u32>,
}

impl<'a> Regions<'a> {
    /// 只管 `networks` 这几张电网。`sources` 是那里还有电的电源，从次序大的到小的：
    /// 次序、节点、是否不烧燃料。
    pub(super) fn new(
        branches: &'a [Branch],
        networks: &[Range<usize>],
        used: &[i64],
        supplies: usize,
        sources: impl Iterator<Item = (u32, usize, bool)>,
    ) -> Self {
        let mut open = vec![false; branches.len()];
        let mut of = vec![NONE; branches.len()];
        let mut heads = Vec::new();
        for at in networks.iter().cloned().flatten() {
            let b = &branches[at];
            // 根的容量是 0，总是自成一块。
            open[at] = used[at] < b.capacity;
            of[at] = if open[at] {
                of[b.parent as usize]
            } else {
                heads.push([NONE; 2]);
                heads.len() as u32 - 1
            };
        }
        let seat = Seat {
            before: [NONE; 2],
            after: [NONE; 2],
            free: false,
        };
        let mut this = Self {
            branches,
            open,
            of,
            heads,
            seats: vec![seat; supplies],
            local: vec![NONE; branches.len()],
            next: vec![NONE; supplies],
            sides: Default::default(),
            moved: Vec::new(),
        };
        for (rank, node, free) in sources {
            this.next[rank as usize] = std::mem::replace(&mut this.local[node], rank);
            this.seats[rank as usize].free = free;
            for class in 0..=usize::from(free) {
                this.lead(this.of[node], rank, class);
            }
        }
        this
    }

    /// 排到一块的名单最前面。
    fn lead(&mut self, region: u32, rank: u32, class: usize) {
        let second = std::mem::replace(&mut self.heads[region as usize][class], rank);
        self.seats[rank as usize].before[class] = NONE;
        self.seats[rank as usize].after[class] = second;
        if second != NONE {
            self.seats[second as usize].before[class] = rank;
        }
    }

    /// 从名单里去掉。
    fn leave(&mut self, region: u32, rank: u32, class: usize) {
        let seat = self.seats[rank as usize];
        let (before, after) = (seat.before[class], seat.after[class]);
        match before {
            NONE => self.heads[region as usize][class] = after,
            _ => self.seats[before as usize].after[class] = after,
        }
        if after != NONE {
            self.seats[after as usize].before[class] = before;
        }
    }

    /// 从这个节点够得到的最靠前的电源。
    pub(super) fn first(&mut self, at: usize, class: usize, supplies: &[Supply]) -> Option<usize> {
        let region = self.of[at];
        loop {
            let rank = self.heads[region as usize][class];
            if rank == NONE {
                return None;
            }
            if supplies[rank as usize].left != 0 {
                return Some(rank as usize);
            }
            self.leave(region, rank, class);
        }
    }

    /// `at` 上面的电缆满了，两头分开。
    pub(super) fn close(&mut self, at: usize, supplies: &[Supply]) {
        self.open[at] = false;
        // 两头轮流各走一步，先走完的就是小的那半。
        let mut sides = std::mem::take(&mut self.sides);
        sides[0].start(at as u32);
        sides[1].start(self.branches[at].parent);
        let mut turn = 0;
        while sides[turn].step(self) {
            turn = 1 - turn;
        }
        let (old, region) = (self.of[at], self.heads.len() as u32);
        self.heads.push([NONE; 2]);
        let mut moved = std::mem::take(&mut self.moved);
        for &(node, _) in &sides[turn].found {
            self.of[node as usize] = region;
            let mut rank = self.local[node as usize];
            while rank != NONE {
                if supplies[rank as usize].left != 0 {
                    moved.push(rank);
                }
                rank = self.next[rank as usize];
            }
        }
        moved.sort_unstable();
        for rank in moved.drain(..).rev() {
            for class in 0..=usize::from(self.seats[rank as usize].free) {
                self.leave(old, rank, class);
                self.lead(region, rank, class);
            }
        }
        (self.sides, self.moved) = (sides, moved);
    }
}

/// 沿没满的电缆一步步走遍一块。
#[derive(Default)]
struct Walk {
    /// 找到的节点，和是从哪个邻居过来的。
    found: Vec<(u32, u32)>,
    /// 正在看第几个的邻居，和它的下一个分支。`NONE` 表示该看上游了。
    head: usize,
    child: u32,
}

impl Walk {
    fn start(&mut self, at: u32) {
        self.found.clear();
        self.found.push((at, NONE));
        self.head = 0;
        self.child = NONE;
    }

    /// 看一个邻居。走完了返回假。
    fn step(&mut self, regions: &Regions) -> bool {
        let Some(&(at, from)) = self.found.get(self.head) else {
            return false;
        };
        let b = &regions.branches[at as usize];
        let (near, by) = if self.child == NONE {
            self.child = at + 1;
            (b.parent, at)
        } else if self.child < b.end {
            let child = self.child;
            self.child = regions.branches[child as usize].end;
            (child, child)
        } else {
            self.head += 1;
            self.child = NONE;
            return true;
        };
        if near != from && regions.open[by as usize] {
            self.found.push((near, at));
        }
        true
    }
}
