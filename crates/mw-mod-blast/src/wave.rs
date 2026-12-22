//! 冲击波的传播：按剩余强度从高到低处理的多源最短路。

use crate::cell::{BlastRead, Cell, CellKind};
use crate::page::{index, local, Page, ABSENT, UNKNOWN};
use crate::Pos;
use mw_world::CHUNK_VOLUME;
use std::collections::BTreeMap;

/// 强度档数，须大于单个炸药的最大起始强度。
pub(crate) const LEVELS: usize = 512;

/// 26 个相邻方向与距离，正、面斜、体斜按 5、7、9 计。
const STEPS: [(i32, i32, i32, u32); 26] = steps();

const fn steps() -> [(i32, i32, i32, u32); 26] {
    let mut out = [(0, 0, 0, 0); 26];
    let (mut n, mut i) = (0, 0);
    while i < 27 {
        let (x, y, z) = (i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1);
        let far = x * x + y * y + z * z;
        if far > 0 {
            out[n] = (x, y, z, 3 + 2 * far as u32);
            n += 1;
        }
        i += 1;
    }
    out
}

/// 一片正在传播的冲击波。同时或接连起爆的炸药都汇入同一片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Wave {
    /// 第几片波，供实体区分新旧。
    pub(crate) id: u64,
    /// 开始后走过的步数。
    pub(crate) age: u16,
    pub(crate) pages: Vec<Page>,
    /// 区块到页号；[`ABSENT`] 是没有加载的区块。
    pub(crate) index: BTreeMap<Pos, u32>,
    /// 按强度分桶的待处理格，值为“页号 << 12 | 格下标”。
    pub(crate) queue: Vec<Vec<u32>>,
    pub(crate) top: usize,
}

/// 一步里波新到达的格子。
#[derive(Default)]
pub(crate) struct Reached {
    pub(crate) broken: Vec<Pos>,
    pub(crate) charges: Vec<Pos>,
}

impl Wave {
    pub(crate) fn new(id: u64) -> Self {
        Self {
            id,
            age: 0,
            pages: Vec::new(),
            index: BTreeMap::new(),
            queue: vec![Vec::new(); LEVELS],
            top: 0,
        }
    }

    /// 没有待处理的格子了。
    pub(crate) fn settled(&self) -> bool {
        self.queue[..=self.top].iter().all(Vec::is_empty)
    }

    fn page(&mut self, view: &dyn BlastRead, chunk: Pos) -> u32 {
        if let Some(&id) = self.index.get(&chunk) {
            return id;
        }
        let mut cells = Box::new([Cell::AIR; CHUNK_VOLUME]);
        let id = if view.chunk(chunk, &mut cells) {
            self.pages.push(Page::new(chunk, cells));
            self.pages.len() as u32 - 1
        } else {
            ABSENT
        };
        self.index.insert(chunk, id);
        id
    }

    /// 炸药在 `p` 起爆。这一格从此不再是炸药。
    pub(crate) fn burst(&mut self, view: &dyn BlastRead, p: Pos, strength: u16) {
        let id = self.page(view, p.map(|v| v >> 4));
        if id == ABSENT {
            return;
        }
        let i = index(p);
        let page = &mut self.pages[id as usize];
        page.spend(i);
        if page.best[i] < strength {
            page.best[i] = strength;
            page.when[i] = self.age;
            let level = usize::from(strength).min(LEVELS - 1);
            self.queue[level].push((id << 12) | i as u32);
            self.top = self.top.max(level);
        }
    }

    /// 至多处理 `budget` 格，新炸掉的格数到了 `budget` 也停：稀疏的波一格能带出二十几格，
    /// 宿主写世界和各系统收事件的开销都看后者。
    pub(crate) fn spread(&mut self, view: &dyn BlastRead, budget: usize) -> Reached {
        let mut out = Reached::default();
        let mut done = 0;
        while done < budget && out.broken.len() < budget {
            let Some(entry) = self.queue[self.top].pop() else {
                if self.top == 0 {
                    break;
                }
                self.top -= 1;
                continue;
            };
            let (id, i) = ((entry >> 12) as usize, (entry & 4095) as usize);
            // 后来收到了更强的波，这一项作废。
            if usize::from(self.pages[id].best[i]) != self.top {
                continue;
            }
            done += 1;
            self.relax(view, id, i, &mut out);
        }
        out
    }

    fn relax(&mut self, view: &dyn BlastRead, id: usize, i: usize, out: &mut Reached) {
        let left = self.top as u32;
        let l = local(i);
        for &(dx, dy, dz, far) in &STEPS {
            let q = [l[0] + dx, l[1] + dy, l[2] + dz];
            let next = if (q[0] | q[1] | q[2]) & !15 == 0 {
                id
            } else {
                match self.neighbour(view, id, q.map(|v| v >> 4)) {
                    Some(n) => n,
                    None => continue,
                }
            };
            let k = index(q);
            let page = &mut self.pages[next];
            let cost = u32::from(page.cost[k]) * far / 5;
            if cost >= left || left - cost <= u32::from(page.best[k]) {
                continue;
            }
            let now = (left - cost) as u16;
            if page.best[k] == 0 {
                match page.cells[k].kind {
                    CellKind::Breakable => out.broken.push(page.world(k)),
                    CellKind::Charge => out.charges.push(page.world(k)),
                    CellKind::Open | CellKind::Hard => {}
                }
            }
            page.best[k] = now;
            page.when[k] = self.age;
            self.queue[usize::from(now)].push(((next as u32) << 12) | k as u32);
        }
    }

    fn neighbour(&mut self, view: &dyn BlastRead, id: usize, d: Pos) -> Option<usize> {
        let slot = ((d[1] + 1) * 9 + (d[2] + 1) * 3 + d[0] + 1) as usize;
        let mut link = self.pages[id].links[slot];
        if link == UNKNOWN {
            let c = self.pages[id].chunk;
            link = self.page(view, [c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
            self.pages[id].links[slot] = link;
        }
        (link != ABSENT).then_some(link as usize)
    }

    /// 还有效的待处理格，由弱到强、同强度按入队先后。
    pub(crate) fn pending(&self) -> impl Iterator<Item = u32> + '_ {
        self.queue
            .iter()
            .enumerate()
            .flat_map(move |(level, bucket)| {
                bucket.iter().copied().filter(move |e| {
                    let page = &self.pages[(e >> 12) as usize];
                    usize::from(page.best[(e & 4095) as usize]) == level
                })
            })
    }

    /// 某格收到过的最大强度和收到的时刻。
    pub(crate) fn felt(&self, p: Pos) -> Option<(u16, u16)> {
        let &id = self.index.get(&p.map(|v| v >> 4))?;
        let page = self.pages.get(id as usize)?;
        let i = index(p);
        (page.best[i] > 0).then(|| (page.best[i], page.when[i]))
    }
}
