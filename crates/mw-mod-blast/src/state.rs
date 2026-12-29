//! 爆炸域状态：点着的炸药、正在传播的波与时钟。

use crate::cell::{BlastRead, CellKind};
use crate::crowd::{neighbours, strength};
use crate::fresh::Fresh;
use crate::hold::Hold;
use crate::wave::Wave;
use crate::{Pos, CELLS_PER_STEP, CHARGES_PER_STEP, MAX_FUSE_MS, MAX_STEPS, STEP_MS};
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};
mod step;

/// 炸药所在的区块没加载时，隔这么多步再看一次。
const RETRY_STEPS: u64 = 10;
/// 每步至多查看的到期引信条数，多数引信作废时也不会一步查完全部。
const LOOKS_PER_STEP: usize = 4 * CHARGES_PER_STEP;
/// 每步至多为起爆新铺开的区块数。铺一个区块要抄下整区块的格子，散得很开的炸药分几步起爆。
const FRESH_CHUNKS_PER_STEP: usize = 256;

/// 炸药在到期前这么多步换成点着的样子。
const ARM_STEPS: u64 = 10;

/// 一步的产出。宿主按当下的方块核对后写进世界。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blown {
    /// 起爆的炸药，升序，应当变成空气，不掉落。
    pub fired: Vec<Pos>,
    /// 被炸掉的格子，升序。
    pub broken: Vec<Pos>,
    /// 马上要炸的炸药，应当换成点着的样子。
    pub armed: Vec<Pos>,
}

impl Blown {
    /// 这一步什么都没发生。
    pub fn is_empty(&self) -> bool {
        self.fired.is_empty() && self.broken.is_empty() && self.armed.is_empty()
    }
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
    /// 连锁传播速度，格每秒；0 为默认。
    pub(crate) speed: u16,
    /// 这一轮的点火处与起爆步，见 `chain.rs`。
    pub(crate) origins: Vec<(Pos, u64)>,
    pub(crate) wave: Option<Wave>,
    /// 上次结算伤害以来传完的波，见 [`Self::close_round`]。不存档。
    pub(crate) faded: Vec<Wave>,
    /// 等区块载入的进度，见 `hold.rs`。不存档。
    pub(crate) hold: Hold,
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
        self.delay(steps.saturating_sub(self.steps));
    }

    /// 放弃欠下的步数，从当下接着走，引信跟着顺延，剩余时间不变。
    /// 用于载入存档：欠时只该抹平几帧卡顿，带进新的一局会让引信和冲击波长时间加速。
    pub fn drop_backlog(&mut self) {
        self.delay((self.now_ms / STEP_MS).saturating_sub(self.steps));
    }

    /// 时钟往前走 `gap` 步而什么都不发生，引信跟着顺延。
    pub(crate) fn delay(&mut self, gap: u64) {
        self.steps += gap;
        if gap > 0 {
            self.origins.iter_mut().for_each(|(_, t)| *t += gap);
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

    /// 同 [`Self::lit`]，但先到期的在前。只看前几根时不必翻完全部。
    pub fn soonest(&self) -> impl Iterator<Item = (Pos, u64)> + '_ {
        let left = |t: u64| (t * STEP_MS).saturating_sub(self.now_ms);
        self.due.iter().map(move |&(t, p)| (p, left(t)))
    }

    /// 这个位置的炸药是否正烧着引信。
    pub fn is_lit(&self, pos: Pos) -> bool {
        self.lit.contains_key(&pos)
    }

    /// 没有点着的炸药，也没有在传播的波。
    pub fn is_idle(&self) -> bool {
        self.lit.is_empty() && self.wave.as_ref().is_none_or(Wave::settled)
    }

    /// 下一步有没有正事要做：有波在传，或有引信到期。只烧着引信时几乎不花时间。
    pub fn is_busy(&self) -> bool {
        let due = self
            .due
            .first()
            .is_some_and(|&(at, _)| at <= self.steps + 1);
        due || self.wave.as_ref().is_some_and(|w| !w.settled())
    }

    /// 放弃没传完的波，引信照旧。世界比本状态新时用：接着传会把已经炸过的地方再算一遍。
    pub fn drop_wave(&mut self) {
        self.wave = None;
        self.faded.clear();
        self.hold = Hold::default();
    }

    /// 点燃这些位置上的炸药，`fuse_ms` 后起爆，返回新点着的个数。只排队，不改方块。
    /// 不是炸药的位置忽略；已经点着的保留较早的到期时刻，重复点燃没有副作用。
    pub fn ignite(&mut self, view: &dyn BlastRead, sites: &[Pos], fuse_ms: u64) -> usize {
        let before = self.lit.len();
        let fuse = fuse_ms.min(MAX_FUSE_MS).div_ceil(STEP_MS).max(1);
        if self.is_idle() {
            self.origins.clear();
        }
        let mut origin = None;
        for &p in sites {
            if view.cell(p).is_some_and(|c| c.kind == CellKind::Charge) {
                self.light(p, self.steps + fuse);
                origin.get_or_insert(p);
            }
        }
        if let Some(p) = origin.filter(|_| self.lit.len() > before) {
            self.add_origin(p, self.steps + fuse);
        }
        self.lit.len() - before
    }

    /// 在指定位置立即注入一发单点冲击波（例如炸药矿车起爆），不要求该格是炸药方块。
    pub fn detonate_at(&mut self, view: &dyn BlastRead, pos: Pos) -> bool {
        if self.wave.as_ref().is_some_and(Wave::is_full) || view.cell(pos).is_none() {
            return false;
        }
        if self.is_idle() {
            self.origins.clear();
        }
        let wave = self.wave.get_or_insert_with(|| {
            self.waves += 1;
            Wave::new(self.waves)
        });
        wave.burst(view, pos, strength(1));
        true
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
    ///
    /// 波经过的区块没加载时整个停下来等，见 `hold.rs`。
    pub fn advance(&mut self, view: &dyn BlastRead, now_ms: u64) -> Vec<Blown> {
        self.now_ms = self.now_ms.max(now_ms);
        let mut out = Vec::new();
        if self.waiting(view) {
            return out;
        }
        // 什么都没有时空步没有结果，直接走到当下，不攒欠步。
        if self.lit.is_empty() && self.wave.is_none() {
            self.origins.clear();
            self.drop_backlog();
            return out;
        }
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
}
