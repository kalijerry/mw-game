//! 爆炸域状态：点着的炸药、正在传播的波与时钟。

use crate::cell::{BlastRead, Cell, CellKind, ChunkCells};
use crate::crowd::{neighbours, strength};
use crate::page::index;
use crate::wave::Wave;
use crate::{Pos, CELLS_PER_STEP, CHAIN_FUSE_MS, CHARGES_PER_STEP, MAX_STEPS, STEP_MS};
use mw_world::CHUNK_VOLUME;
use std::collections::{BTreeMap, BTreeSet};

/// 一步的产出。宿主按当下的方块核对后写进世界。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blown {
    /// 起爆的炸药，升序，应当变成空气，不掉落。
    pub fired: Vec<Pos>,
    /// 被炸掉的格子，升序。
    pub broken: Vec<Pos>,
}

impl Blown {
    /// 这一步什么都没发生。
    pub fn is_empty(&self) -> bool {
        self.fired.is_empty() && self.broken.is_empty()
    }
}

/// 宿主的视图叠上本次推进里已经炸掉的格子：后一步看得到前一步的结果，
/// 一次补算几步与分几次推进读到的世界相同。
struct Fresh<'a> {
    view: &'a dyn BlastRead,
    /// 每区块一张位图。
    gone: BTreeMap<Pos, Box<[u64; CHUNK_VOLUME / 64]>>,
}

impl Fresh<'_> {
    fn clear(&mut self, cells: &[Pos]) {
        for &p in cells {
            let bits = self.gone.entry(p.map(|v| v >> 4));
            let i = index(p);
            bits.or_insert_with(|| Box::new([0; CHUNK_VOLUME / 64]))[i / 64] |= 1 << (i % 64);
        }
    }
}

impl BlastRead for Fresh<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let gone = self.gone.get(&p.map(|v| v >> 4));
        let i = index(p);
        if gone.is_some_and(|bits| (bits[i / 64] >> (i % 64)) & 1 == 1) {
            return Some(Cell::AIR);
        }
        self.view.cell(p)
    }

    fn chunk(&self, chunk: Pos, out: &mut ChunkCells) -> bool {
        let loaded = self.view.chunk(chunk, out);
        if let Some(bits) = self.gone.get(&chunk) {
            for (i, cell) in out.iter_mut().enumerate() {
                if (bits[i / 64] >> (i % 64)) & 1 == 1 {
                    *cell = Cell::AIR;
                }
            }
        }
        loaded
    }
}

/// 一个实体对冲击波的感受进度，由宿主替每个实体保管，不必存档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exposure {
    wave: u64,
    seen: u16,
    felt: u16,
}

/// 实体挨到的一下。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// 这一下比同一片波此前最重的一下多出来的强度。
    pub force: u16,
    /// 被推开的方向：从强处指向弱处，未归一化。
    pub push: [i32; 3],
}

/// 爆炸域状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlastState {
    pub(crate) now_ms: u64,
    pub(crate) steps: u64,
    /// 点着的炸药与到期步。
    pub(crate) lit: BTreeMap<Pos, u64>,
    /// 同一份内容按到期步排序。
    pub(crate) due: BTreeSet<(u64, Pos)>,
    pub(crate) waves: u64,
    pub(crate) wave: Option<Wave>,
    /// 本次推进里传完的波，留到下一次推进，供宿主结算伤害。不存档。
    pub(crate) faded: Vec<Wave>,
}

impl BlastState {
    /// 从游戏毫秒 `now_ms` 起的空状态。
    pub fn at(now_ms: u64) -> Self {
        Self {
            now_ms,
            steps: now_ms / STEP_MS,
            ..Self::default()
        }
    }

    /// 把停放的那段时间整体跳过，引信跟着顺延。已不早于该时刻则什么都不做。
    pub fn skip_to(&mut self, now_ms: u64) {
        let steps = now_ms / STEP_MS;
        if now_ms <= self.now_ms {
            return;
        }
        self.now_ms = now_ms;
        let gap = steps.saturating_sub(self.steps);
        self.steps += gap;
        if gap > 0 {
            self.lit.values_mut().for_each(|t| *t += gap);
            self.due = self.lit.iter().map(|(&p, &t)| (t, p)).collect();
        }
    }

    /// 已收到的最晚游戏毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// 点着还没起爆的炸药与剩余引信（游戏毫秒），按位置升序。
    pub fn lit(&self) -> impl Iterator<Item = (Pos, u64)> + '_ {
        let left = |t: u64| (t * STEP_MS).saturating_sub(self.now_ms);
        self.lit.iter().map(move |(&p, &t)| (p, left(t)))
    }

    /// 这个位置的炸药是否正烧着引信。
    pub fn is_lit(&self, pos: Pos) -> bool {
        self.lit.contains_key(&pos)
    }

    /// 没有点着的炸药，也没有在传播的波。
    pub fn is_idle(&self) -> bool {
        self.lit.is_empty() && self.wave.as_ref().is_none_or(Wave::settled)
    }

    /// 点燃这些位置上的炸药，`fuse_ms` 后起爆，返回新点着的个数。只排队，不改方块。
    /// 不是炸药的位置忽略；已经点着的保留较早的到期时刻，重复点燃没有副作用。
    pub fn ignite(&mut self, view: &dyn BlastRead, sites: &[Pos], fuse_ms: u64) -> usize {
        let before = self.lit.len();
        for &p in sites {
            if view.cell(p).is_some_and(|c| c.kind == CellKind::Charge) {
                self.light(p, self.steps + fuse_ms.div_ceil(STEP_MS).max(1));
            }
        }
        self.lit.len() - before
    }

    fn light(&mut self, p: Pos, at: u64) {
        match self.lit.get(&p) {
            Some(&old) if old <= at => return,
            Some(&old) => {
                self.due.remove(&(old, p));
            }
            None => {}
        }
        self.lit.insert(p, at);
        self.due.insert((at, p));
    }

    /// 推进到 `now_ms`，一次至多 [`MAX_STEPS`] 步，欠下的留给下一次。
    /// 每个有动静的步各给一份，次序就是先后，宿主按步结算才与推进的切法无关。
    pub fn advance(&mut self, view: &dyn BlastRead, now_ms: u64) -> Vec<Blown> {
        self.now_ms = self.now_ms.max(now_ms);
        let mut out = Vec::new();
        self.faded.clear();
        let mut fresh = Fresh {
            view,
            gone: BTreeMap::new(),
        };
        for _ in 0..MAX_STEPS {
            if self.steps >= self.now_ms / STEP_MS {
                break;
            }
            let mut blown = self.step(&fresh);
            fresh.clear(&blown.fired);
            fresh.clear(&blown.broken);
            blown.broken.sort_unstable();
            if !blown.is_empty() {
                out.push(blown);
            }
        }
        out
    }

    fn step(&mut self, view: &dyn BlastRead) -> Blown {
        let mut out = Blown::default();
        self.steps += 1;
        // 传完的波在下一步收走，之后的起爆另算一片，与宿主怎样切分推进无关。
        if self.wave.as_ref().is_some_and(Wave::settled) {
            self.faded.extend(self.wave.take());
        }
        if let Some(wave) = &mut self.wave {
            wave.age = wave.age.saturating_add(1);
        }
        let sites = self.expired(view);
        if !sites.is_empty() {
            let wave = self.wave.get_or_insert_with(|| {
                self.waves += 1;
                Wave::new(self.waves)
            });
            for (&p, n) in sites.iter().zip(neighbours(&sites)) {
                wave.burst(view, p, strength(n));
            }
            out.fired = sites;
        }
        let Some(wave) = &mut self.wave else {
            return out;
        };
        let reached = wave.spread(view, CELLS_PER_STEP);
        out.broken = reached.broken;
        let at = self.steps + CHAIN_FUSE_MS / STEP_MS;
        for p in reached.charges {
            self.light(p, at);
        }
        out
    }

    /// 取出到期的炸药。引信烧着时被挖走或换掉的不算。
    fn expired(&mut self, view: &dyn BlastRead) -> Vec<Pos> {
        let mut sites = Vec::new();
        while let Some(&(at, p)) = self.due.first() {
            if at > self.steps || sites.len() >= CHARGES_PER_STEP {
                break;
            }
            self.due.pop_first();
            self.lit.remove(&p);
            let charge = view.cell(p).is_some_and(|c| c.kind == CellKind::Charge);
            if charge {
                sites.push(p);
            }
        }
        sites.sort_unstable();
        sites
    }

    /// 实体在 `pos` 是否又挨了一下。每次推进后对每个实体调用一次。
    ///
    /// 只算上次查看以来波新到达的格子，事后走进弹坑不会受伤；
    /// 同一片波里更强的后续只补差额，不会把每一小步都算成一次完整伤害。
    pub fn expose(&self, entity: &mut Exposure, pos: Pos) -> Option<Hit> {
        let hits = self.faded.iter().chain(&self.wave);
        hits.filter_map(|wave| wave.strike(entity, pos))
            .max_by_key(|hit| hit.force)
    }
}

impl Wave {
    fn strike(&self, entity: &mut Exposure, pos: Pos) -> Option<Hit> {
        if entity.wave != self.id {
            *entity = Exposure {
                wave: self.id,
                ..Exposure::default()
            };
        }
        let since = std::mem::replace(&mut entity.seen, self.age + 1);
        let (best, when) = self.felt(pos)?;
        if when < since || best <= entity.felt {
            return None;
        }
        let force = best - std::mem::replace(&mut entity.felt, best);
        let level = |d: [i32; 3]| {
            let p = [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]];
            self.felt(p).map_or(0, |f| i32::from(f.0))
        };
        let push = [
            level([-1, 0, 0]) - level([1, 0, 0]),
            level([0, -1, 0]) - level([0, 1, 0]),
            level([0, 0, -1]) - level([0, 0, 1]),
        ];
        Some(Hit { force, push })
    }
}
