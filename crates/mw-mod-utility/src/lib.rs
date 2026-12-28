//! 园区管廊接进工厂：认出管子、进出口站和气柜，每个游戏秒按 [`mw_utility_net`] 搬一次流体，
//! 记一本用能账。
//!
//! 进口站的罐由普通管道灌满，出口站的罐由普通管道接走；气柜高于九成的部分推进它的出罐，
//! 接火炬就烧掉，不接就一直留在柜里。宿主推进时要按 [`UtilitySite::slice_left`] 切步，
//! 结果才与步长无关。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod catalog;
mod ledger;
mod run;
mod save;
mod view;

pub use catalog::{class_of, coal_value, Part, CATALOG, SIGNALS};
pub use ledger::{Account, Ledger};
pub use mw_utility_net::{Class, Short};
pub use view::ParkView;

use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "utility",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["utility"],
    domains: &["workshop_utility"],
};

/// 搬一次流体的间隔。
pub const SLICE_MS: u64 = 1_000;

/// 一个站最近一次搬运的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// 这一秒经手的量。
    pub moved: u64,
    /// 走的流体编号。
    pub fluid: Option<u32>,
    /// 出口站拿不满的原因。
    pub short: Option<Short>,
    /// 所在那张网这一秒的损失。
    pub lost: u64,
}

/// 世界里全部管廊和站。
#[derive(Debug, Default)]
pub struct UtilitySite {
    parts: BTreeMap<BlockId, usize>,
    pieces: BTreeMap<BlockPos, usize>,
    /// 出口站的优先级；没记的是 1。
    priority: BTreeMap<BlockPos, u8>,
    readings: BTreeMap<BlockPos, Reading>,
    ledger: Ledger,
    milestones: Vec<&'static str>,
    slice: u64,
}

impl UtilitySite {
    /// 按方块表认出 [`CATALOG`] 里的方块，方块表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut parts = BTreeMap::new();
        for (index, (name, _)) in CATALOG.iter().enumerate() {
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            for turn in 0..blocks.state(first).map_or(1, |s| s.kind.variants()) {
                parts.insert(BlockId(first.0 + u32::from(turn)), index);
            }
        }
        Self {
            parts,
            ..Self::default()
        }
    }

    /// `pos` 处的站做什么；管子和无关方块为 `None`。
    pub fn station(&self, pos: BlockPos) -> Option<Part> {
        let part = CATALOG[*self.pieces.get(&pos)?].1;
        (!matches!(part, Part::Pipe(_))).then_some(part)
    }

    /// 所有进口站的位置。
    pub fn inlets(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let inlet = |&part: &usize| CATALOG[part].1 == Part::Inlet;
        self.pieces
            .iter()
            .filter(move |(_, part)| inlet(part))
            .map(|(&pos, _)| pos)
    }

    /// `pos` 这个站最近一次搬运的结果。
    pub fn reading(&self, pos: BlockPos) -> Reading {
        self.readings.get(&pos).copied().unwrap_or_default()
    }

    /// 全园的用能账。
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// 出口站的优先级，0 最先。
    pub fn priority(&self, pos: BlockPos) -> u8 {
        self.priority.get(&pos).copied().unwrap_or(1)
    }

    /// 出口站换下一档优先级；不是出口站返回 `false`。
    pub fn cycle_priority(&mut self, pos: BlockPos) -> bool {
        if self.station(pos) != Some(Part::Outlet) {
            return false;
        }
        let next = (self.priority(pos) + 1) % 3;
        self.priority.insert(pos, next);
        self.milestones.push("priority");
        true
    }

    /// 取走上次以来的进展，供任务书计数。
    pub fn take_milestones(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.milestones)
    }

    /// 离下一次搬运还有多少游戏毫秒；世界里没有站时为 [`u64::MAX`]。
    pub fn slice_left(&self, now_ms: u64) -> u64 {
        match self.pieces.is_empty() {
            true => u64::MAX,
            false => SLICE_MS - now_ms % SLICE_MS,
        }
    }
}
