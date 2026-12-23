//! 压差指示灯：嵌在厂房墙上，洁净度到了开工要求亮绿灯（`_lit`），不够或漏气亮红灯（`_ready`），
//! 不挨着厂房时不亮。
//!
//! 每刻只比一遍各厂房的好坏，有厂房变了才重查指示灯。

use crate::alarms::STEP;
use crate::block_spots::BlockSpots;
use mw_mod_plant::PlantSite;
use mw_world::glow::{glow_of, Glow};
use mw_world::{BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;

const GAUGE: &str = "base:plant_gauge";

/// 世界里的压差指示灯。
#[derive(Default)]
pub(crate) struct Gauges {
    looks: Option<Glow>,
    spots: BlockSpots,
    /// 每个指示灯看的是哪个终端；厂房漏了以后认不出内外，靠它知道该亮红灯。
    watched: BTreeMap<BlockPos, BlockPos>,
    /// 上次看到的各厂房空气。
    seen: Vec<(BlockPos, Option<bool>)>,
}

impl Gauges {
    /// 按注册表认出指示灯；没有这种方块或缺发光变体时什么也不做。
    pub(crate) fn new(registry: &dyn BlockRegistry) -> Self {
        let looks = glow_of(registry, GAUGE);
        let kinds = looks.iter().flat_map(|g| [g.base, g.ready, g.lit]);
        Self {
            spots: BlockSpots::new(kinds.collect()),
            looks,
            ..Self::default()
        }
    }

    /// 跟着世界事件记下指示灯的位置。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        if self.spots.apply(world, events) {
            let spots = &self.spots;
            self.watched.retain(|pos, _| spots.contains(*pos));
        }
    }

    /// 外观与厂房状态不一致的指示灯和该换成的方块。
    pub(crate) fn edits(&mut self, world: &World, halls: &PlantSite) -> Vec<(BlockPos, BlockId)> {
        let Some(looks) = self.looks.filter(|_| !self.spots.is_empty()) else {
            return Vec::new();
        };
        let same = halls.airs().eq(self.seen.iter().copied());
        if !same {
            self.seen = halls.airs().collect();
            self.spots.recheck_all();
        }
        let (watched, seen) = (&mut self.watched, &self.seen);
        self.spots.edits(world, |pos, _| {
            let near = STEP.iter().find_map(|&d| halls.hall_at(pos.offset(d)));
            if let Some(terminal) = near {
                watched.insert(pos, terminal);
            }
            let terminal = watched.get(&pos);
            let air = terminal.and_then(|t| seen.iter().find(|(p, _)| p == t));
            Some(match air {
                None => looks.base,
                Some((_, Some(true))) => looks.lit,
                Some(_) => looks.ready,
            })
        })
    }
}
