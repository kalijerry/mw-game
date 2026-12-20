//! 域状态：台账、时钟、名称表、规格与修订。

use crate::ops::run_op;
use crate::{ActorEvent, Op};
use mw_runtime::{ActorBook, ActorSpec, Handle, NameTable, Par, Reject};
use std::collections::{BTreeMap, BTreeSet};

/// 生物域状态。只经 [`crate::commit`] 与读档改变。
#[derive(Clone, Debug)]
pub struct ActorsState {
    pub(crate) book: ActorBook,
    pub(crate) clock_ms: u64,
    pub(crate) names: NameTable,
    pub(crate) config: BTreeMap<String, ActorSpec>,
    pub(crate) specs: BTreeMap<Handle, ActorSpec>,
    pub(crate) seed: u64,
    pub(crate) rev: u64,
    pub(crate) entity_revs: BTreeMap<u64, u64>,
    pub(crate) pending: Vec<ActorEvent>,
}

impl ActorsState {
    /// 空状态。`kinds` 是本世界登记的种类名称（`base:` 命名空间）与规格，名称表按给定顺序编号。
    pub fn new(seed: u64, kinds: &[(&str, ActorSpec)]) -> Result<Self, String> {
        let config: BTreeMap<String, ActorSpec> =
            kinds.iter().map(|(n, s)| ((*n).to_owned(), *s)).collect();
        let names = NameTable::from_names(kinds.iter().map(|(n, _)| (*n).to_owned()).collect())
            .map_err(|e| format!("生物种类名称无效：{e:?}"))?;
        Ok(Self::assemble(seed, config, names, ActorBook::new(), 0))
    }

    pub(crate) fn assemble(
        seed: u64,
        config: BTreeMap<String, ActorSpec>,
        names: NameTable,
        book: ActorBook,
        clock_ms: u64,
    ) -> Self {
        let specs = names
            .names()
            .iter()
            .filter_map(|n| Some((names.handle(n)?, *config.get(n)?)))
            .collect();
        Self {
            book,
            clock_ms,
            names,
            config,
            specs,
            seed,
            rev: 0,
            entity_revs: BTreeMap::new(),
            pending: Vec::new(),
        }
    }

    /// 在空台账上换入读档得到的台账与时钟，规格与名称表不变。
    /// 台账里的种类槽位须在名称表内，否则返回错误。
    pub fn with_book(mut self, book: ActorBook, clock_ms: u64) -> Result<Self, String> {
        let n = self.names.names().len();
        if book
            .active()
            .chain(book.parked())
            .any(|r| r.kind.0 as usize >= n)
        {
            return Err("实体种类槽位超出名称表".into());
        }
        self.book = book;
        self.clock_ms = clock_ms;
        Ok(self)
    }

    /// 单机宿主的就地快路径：同 `check → apply → commit` 的结果（台账、时钟、域修订、
    /// 实体修订），但直接改台账，不复制整份台账，也不入待发队列；事件由返回值交给调用方。
    /// 被拒绝时状态不变。
    pub fn run_local(&mut self, op: &Op, par: Par<'_>) -> Result<Vec<ActorEvent>, Reject> {
        let mut book = std::mem::take(&mut self.book);
        let mut clock = self.clock_ms;
        let out = run_op(self, &mut book, &mut clock, op, par);
        self.book = book;
        let events = out?;
        self.clock_ms = clock;
        if !events.is_empty() || matches!(op, Op::Step { .. } | Op::Advance { .. }) {
            self.rev += 1;
        }
        for id in events.iter().map(ActorEvent::id).collect::<BTreeSet<_>>() {
            *self.entity_revs.entry(id).or_insert(0) += 1;
        }
        Ok(events)
    }

    /// 把时钟直接对齐到 `ms`（不早于现时才动），中间不推进被动游走。用于旧档或单独步进过后
    /// 与调度时钟对齐。
    pub fn skip_clock_to(&mut self, ms: u64) {
        self.clock_ms = self.clock_ms.max(ms);
    }

    /// 取走已入队、等待下一刻发出的生命周期事件。
    pub fn take_events(&mut self) -> Vec<ActorEvent> {
        std::mem::take(&mut self.pending)
    }

    /// 已入队事件数。
    pub fn pending_events(&self) -> usize {
        self.pending.len()
    }
}
