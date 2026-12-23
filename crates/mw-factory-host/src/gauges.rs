//! 压差指示灯与过滤单元：压差指示灯在洁净度到了开工要求时亮绿灯（`_lit`），不够或漏气亮红灯（`_ready`），
//! 不挨着厂房时不亮。过滤单元在所在厂房成形且供电足够时换成运转外观（`_lit`），停电或停机换回本名。
//!
//! 每刻只比一遍各厂房的状态，有厂房变了才重查。

use crate::alarms::STEP;
use crate::block_spots::BlockSpots;
use mw_mod_plant::PlantSite;
use mw_world::glow::{glow_of, Glow};
use mw_world::{BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;

const GAUGE: &str = "base:plant_gauge";
const FILTERS: [&str; 4] = [
    "base:plant_filter_t1",
    "base:plant_filter_t2",
    "base:plant_filter_t3",
    "base:plant_filter_yellow",
];
/// 跨在隔墙顶上的屋顶过滤单元与室内空气只隔着一个斜下邻格。
const ROOF_SIDES: [[i32; 3]; 4] = [[1, -1, 0], [-1, -1, 0], [0, -1, 1], [0, -1, -1]];

/// 世界里的压差指示灯与过滤单元。
#[derive(Default)]
pub(crate) struct Gauges {
    looks: Option<Glow>,
    spots: BlockSpots,
    /// 每个指示灯看的是哪个终端；厂房漏了以后认不出内外，靠它知道该亮红灯。
    watched: BTreeMap<BlockPos, BlockPos>,
    /// 上次看到的各厂房空气。
    seen: Vec<(BlockPos, Option<bool>)>,
    filter_looks: Vec<Glow>,
    filter_spots: BlockSpots,
    filter_watched: BTreeMap<BlockPos, BlockPos>,
    /// 上次看到的各厂房过滤单元供电状态。
    filters_seen: Vec<(BlockPos, bool)>,
}

impl Gauges {
    /// 按注册表认出指示灯和过滤单元；没有某种方块或缺发光变体时跳过它。
    pub(crate) fn new(registry: &dyn BlockRegistry) -> Self {
        let looks = glow_of(registry, GAUGE);
        let kinds = looks.iter().flat_map(|g| [g.base, g.ready, g.lit]);
        let filter_looks: Vec<Glow> = FILTERS
            .iter()
            .filter_map(|n| glow_of(registry, n))
            .collect();
        let filter_kinds = filter_looks
            .iter()
            .flat_map(|g| [g.base, g.ready, g.lit])
            .collect();
        Self {
            spots: BlockSpots::new(kinds.collect()),
            looks,
            filter_spots: BlockSpots::new(filter_kinds),
            filter_looks,
            ..Self::default()
        }
    }

    /// 跟着世界事件记下指示灯和过滤单元的位置。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        if self.spots.apply(world, events) {
            let spots = &self.spots;
            self.watched.retain(|pos, _| spots.contains(*pos));
        }
        if self.filter_spots.apply(world, events) {
            let spots = &self.filter_spots;
            self.filter_watched.retain(|pos, _| spots.contains(*pos));
        }
    }

    /// 外观与厂房状态不一致的指示灯、过滤单元和该换成的方块。
    pub(crate) fn edits(&mut self, world: &World, halls: &PlantSite) -> Vec<(BlockPos, BlockId)> {
        let mut out = self.gauge_edits(world, halls);
        out.extend(self.filter_edits(world, halls));
        out
    }

    fn gauge_edits(&mut self, world: &World, halls: &PlantSite) -> Vec<(BlockPos, BlockId)> {
        let Some(looks) = self.looks.filter(|_| !self.spots.is_empty()) else {
            return Vec::new();
        };
        if !halls.airs().eq(self.seen.iter().copied()) {
            self.seen = halls.airs().collect();
            self.spots.recheck_all();
        }
        let (watched, seen) = (&mut self.watched, &self.seen);
        self.spots.edits(world, |pos, _| {
            if let Some(terminal) = STEP.iter().find_map(|&d| halls.hall_at(pos.offset(d))) {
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

    fn filter_edits(&mut self, world: &World, halls: &PlantSite) -> Vec<(BlockPos, BlockId)> {
        if self.filter_looks.is_empty() || self.filter_spots.is_empty() {
            return Vec::new();
        }
        if !halls.filters_on().eq(self.filters_seen.iter().copied()) {
            self.filters_seen = halls.filters_on().collect();
            self.filter_spots.recheck_all();
        }
        let (looks, watched, seen) = (
            &self.filter_looks,
            &mut self.filter_watched,
            &self.filters_seen,
        );
        self.filter_spots.edits(world, |pos, now| {
            let glow = looks
                .iter()
                .find(|g| now == g.base || now == g.ready || now == g.lit)?;
            if let Some(terminal) = STEP
                .iter()
                .chain(ROOF_SIDES.iter())
                .find_map(|&d| halls.hall_at(pos.offset(d)))
            {
                watched.insert(pos, terminal);
            }
            let on = watched
                .get(&pos)
                .and_then(|t| seen.iter().find(|(p, _)| p == t))
                .is_some_and(|(_, on)| *on);
            Some(if on { glow.lit } else { glow.base })
        })
    }
}
