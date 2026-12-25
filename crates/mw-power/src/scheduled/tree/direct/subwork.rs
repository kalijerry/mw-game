//! `direct::draw` 并行路径复用的单子树工作缓冲与局部配对堆操作。

use super::super::compact::Branch;
use super::super::NONE;
use super::Sum;

/// 可跨步复用的单子树工作缓冲。
pub(super) struct SubWork {
    pub(super) start: usize,
    pub(super) end: usize,
    /// `(全局 supply 下标, 子树内局部节点号, 供给上限)`。
    pub(super) items: Vec<(u32, u32, i64)>,
    sums: Vec<Sum>,
    pub(super) range: Vec<(i64, i64)>,
    first_tops: Vec<u32>,
    pub(super) first_links: Vec<(u32, u32)>,
    last_tops: Vec<u32>,
    pub(super) last_links: Vec<(u32, u32)>,
    pub(super) root_sum: Sum,
    pub(super) root_first: u32,
    pub(super) root_last: u32,
    pub(super) ok: bool,
}

impl SubWork {
    pub(super) fn reset(&mut self, start: usize, end: usize) {
        self.start = start;
        self.end = end;
        self.items.clear();
        self.root_sum = Sum::default();
        self.root_first = NONE;
        self.root_last = NONE;
        self.ok = true;
    }

    pub(super) fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            items: Vec::new(),
            sums: Vec::new(),
            range: Vec::new(),
            first_tops: Vec::new(),
            first_links: Vec::new(),
            last_tops: Vec::new(),
            last_links: Vec::new(),
            root_sum: Sum::default(),
            root_first: NONE,
            root_last: NONE,
            ok: true,
        }
    }

    pub(super) fn run(&mut self, branches: &[Branch], served: &[i64]) {
        let len = self.end - self.start;
        self.sums.clear();
        self.sums.reserve(len.saturating_sub(self.sums.capacity()));
        self.sums
            .extend(served[self.start..self.end].iter().map(|&demand| Sum {
                demand,
                ..Sum::default()
            }));
        let m = self.items.len();
        self.range.clear();
        self.range.reserve(m.saturating_sub(self.range.capacity()));
        self.first_tops.clear();
        self.first_tops.resize(len, NONE);
        self.last_tops.clear();
        self.last_tops.resize(len, NONE);
        self.first_links.clear();
        self.first_links.resize(m, (NONE, NONE));
        self.last_links.clear();
        self.last_links.resize(m, (NONE, NONE));
        // `items` 按全局 rank 升序放入，局部下标大小与全局 rank 大小完全一致。
        for (li, &(_, local_node, avail)) in self.items.iter().enumerate() {
            self.range.push((0, avail));
            self.sums[local_node as usize].most += avail;
            let li = li as u32;
            let n = local_node as usize;
            self.first_tops[n] = join(&mut self.first_links, self.first_tops[n], li, false);
            self.last_tops[n] = join(&mut self.last_links, self.last_tops[n], li, true);
        }
        let mut ok = true;
        for local in (0..len).rev() {
            let b = &branches[self.start + local];
            if b.parent == NONE {
                continue;
            }
            let mut sum = self.sums[local];
            let (low, high) = (sum.demand - b.capacity, sum.demand + b.capacity);
            while sum.least < low {
                let top = self.first_tops[local];
                let Some((least, most)) = self.range.get_mut(top as usize) else {
                    ok = false;
                    break;
                };
                let more = (low - sum.least).min(*most - *least);
                *least += more;
                sum.least += more;
                if least == most {
                    pop(&mut self.first_tops, &mut self.first_links, local, false);
                }
            }
            while sum.most > high {
                let top = self.last_tops[local];
                let Some((least, most)) = self.range.get_mut(top as usize) else {
                    ok = false;
                    break;
                };
                let less = (sum.most - high).min(*most - *least);
                *most -= less;
                sum.most -= less;
                if least == most {
                    pop(&mut self.last_tops, &mut self.last_links, local, true);
                }
            }
            if !ok {
                break;
            }
            self.sums[local] = sum;
            if local > 0 {
                let up_local = b.parent as usize - self.start;
                self.first_tops[up_local] = join(
                    &mut self.first_links,
                    self.first_tops[up_local],
                    self.first_tops[local],
                    false,
                );
                self.last_tops[up_local] = join(
                    &mut self.last_links,
                    self.last_tops[up_local],
                    self.last_tops[local],
                    true,
                );
                let up = &mut self.sums[up_local];
                up.demand += sum.demand;
                up.least += sum.least;
                up.most += sum.most;
            }
        }
        self.ok = ok;
        if !ok {
            return;
        }
        self.root_sum = self.sums[0];
        self.root_first = self.first_tops[0];
        self.root_last = self.last_tops[0];
    }
}

fn join(links: &mut [(u32, u32)], a: u32, b: u32, last: bool) -> u32 {
    if a == NONE || b == NONE {
        return a.min(b);
    }
    let (top, under) = if (a < b) != last { (a, b) } else { (b, a) };
    links[under as usize].1 = links[top as usize].0;
    links[top as usize].0 = under;
    top
}

fn pop(tops: &mut [u32], links: &mut [(u32, u32)], at: usize, last: bool) {
    let mut rest = links[tops[at] as usize].0;
    let mut pairs = NONE;
    while rest != NONE {
        let a = rest;
        let b = std::mem::replace(&mut links[a as usize].1, NONE);
        rest = match b {
            NONE => NONE,
            b => std::mem::replace(&mut links[b as usize].1, NONE),
        };
        let pair = join(links, a, b, last);
        links[pair as usize].1 = pairs;
        pairs = pair;
    }
    let mut top = NONE;
    while pairs != NONE {
        let next = std::mem::replace(&mut links[pairs as usize].1, NONE);
        top = join(links, top, pairs, last);
        pairs = next;
    }
    tops[at] = top;
}
