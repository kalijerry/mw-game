//! 冷量网络接进工厂：认出冷管、冷站和用冷的机器，按 [`mw_cold`] 分冷量，让分不够的机器放慢。
//!
//! 冷却水管和冷管是两套方块，互不相通：冷却塔一类把热排掉，经冷却水管送给制冷机组和要冷却水的
//! 机器；制冷机组经冷管出冷水或冷冻盐水。出冷的机器只有自己在干活时才算冷源。
//!
//! 液氦走第三套低温管。别的玩法要知道自己的设备冷不冷，用 [`ColdSite::cryo`]。
//!
//! 冷量在世界变化时和每隔 [`SLICE_MS`] 游戏毫秒的整刻重算一次，宿主推进时要按
//! [`ColdSite::slice_left`] 切步，结果才与步长无关。
#![warn(missing_docs)]

mod parts;
mod save;
mod solve;

pub use parts::{ColdKind, Line, CATALOG};
pub use solve::ColdReading;

use mw_cold::Grade;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "cold",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["cold"],
    domains: &["workshop_cold"],
};

/// 重算冷量的间隔。
pub const SLICE_MS: u64 = 1_000;

/// 世界里全部冷管和用冷、出冷的机器。
#[derive(Debug, Default)]
pub struct ColdSite {
    /// 方块编号到它在 [`CATALOG`] 里的下标。
    parts: BTreeMap<BlockId, usize>,
    pieces: BTreeMap<BlockPos, usize>,
    /// 上一次重算的结果。
    readings: BTreeMap<BlockPos, ColdReading>,
    /// 上一次重算时的第几个时间片。
    slice: u64,
    dirty: bool,
}

impl ColdSite {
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

    /// `pos` 这台机器上次分到的冷量；不要冷量的为 `None`。
    pub fn reading(&self, pos: BlockPos) -> Option<ColdReading> {
        self.readings.get(&pos).copied()
    }

    /// 查一批设备此刻有没有深冷，次序和 `devices` 一致，`true` 为冷。
    ///
    /// 设备自己那格或六个相邻格里有一块超导磁体、并且这块磁体上次重算时分足了液氦，就算冷。
    /// 结果只随游戏时间的整刻和布局变化而变；失冷以后怎么办由调用方决定。
    pub fn cryo(&self, devices: &[BlockPos]) -> Vec<bool> {
        let cold = |pos| {
            let reading = self.readings.get(&pos);
            reading.is_some_and(|r| r.grade == Grade::Helium && r.permille >= 1000)
        };
        let touching = |&p: &BlockPos| {
            const STEPS: [[i32; 3]; 7] = [
                [0, 0, 0],
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ];
            STEPS.iter().any(|&d| cold(p.offset(d)))
        };
        devices.iter().map(touching).collect()
    }

    /// 每一格超导电缆此刻每秒能过多少电：分足冷量为保冷值，否则为失冷值。
    ///
    /// 宿主每次重算后把它交给电网。
    pub fn cables(&self) -> impl Iterator<Item = (BlockPos, u64)> + '_ {
        self.pieces.iter().filter_map(|(&pos, &part)| {
            let ColdKind::Cable { cold, warm, .. } = CATALOG[part].1 else {
                return None;
            };
            let fed = self.readings.get(&pos).is_some_and(|r| r.permille >= 1000);
            Some((pos, if fed { cold } else { warm }))
        })
    }

    /// 离下一个重算整刻还有多少游戏毫秒；世界里没有用冷的东西时为 [`u64::MAX`]。
    pub fn slice_left(&self, now_ms: u64) -> u64 {
        match self.pieces.is_empty() {
            true => u64::MAX,
            false => SLICE_MS - now_ms % SLICE_MS,
        }
    }
}
