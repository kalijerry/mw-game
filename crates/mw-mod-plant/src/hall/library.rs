//! 哪些机台收得到工艺库下发的卡。
//!
//! 一种机台（型号加配方）合成一组生产，所以要这一种的每一台都挨着工艺库或接通的数据线。

use std::collections::{BTreeMap, BTreeSet};

use mw_plant_line::GroupId;
use mw_plant_parts::Module;
use mw_world::BlockPos;

use super::{window::key, Hall};
use crate::catalog::{Catalog, Part};

/// 工艺库的方块名，不带 `base:`。
pub const LIBRARY: &str = "process_library";
/// 数据线的方块名，不带 `base:`。
pub const DATA_LINE: &str = "data_line";

fn near(p: BlockPos) -> [BlockPos; 6] {
    [
        p.offset([1, 0, 0]),
        p.offset([-1, 0, 0]),
        p.offset([0, 1, 0]),
        p.offset([0, -1, 0]),
        p.offset([0, 0, 1]),
        p.offset([0, 0, -1]),
    ]
}

impl Hall {
    fn placed(&self, catalog: &Catalog, name: &str) -> BTreeSet<BlockPos> {
        let named =
            |b| matches!(catalog.part(b), Some(Part::Module(Module::Stage(s))) if s == name);
        let pieces = self.pieces.iter().filter(|(_, &b)| named(b));
        pieces.map(|(&p, _)| p).collect()
    }

    /// 厂房里有没有工艺库。
    pub(crate) fn has_library(&self, catalog: &Catalog) -> bool {
        !self.placed(catalog, LIBRARY).is_empty()
    }

    /// 这些开得了工的机台里，哪几种整组接到了工艺库。
    pub(super) fn linked_kinds(
        &self,
        catalog: &Catalog,
        devices: &BTreeMap<BlockPos, usize>,
    ) -> BTreeSet<String> {
        let lines = self.placed(catalog, DATA_LINE);
        let reached = mw_process_window::connected(&self.placed(catalog, LIBRARY), &lines, near);
        let mut all: BTreeMap<usize, bool> = BTreeMap::new();
        for (pos, &index) in devices {
            let span = self.pieces.get(pos).and_then(|b| catalog.spans.get(b));
            let span = span.copied().unwrap_or_default();
            let touches = span
                .covered(*pos)
                .any(|c| near(c).iter().any(|n| reached.contains(n)));
            *all.entry(index).or_insert(true) &= touches;
        }
        let windowed = all.into_iter().filter(|&(_, ok)| ok);
        let specs = windowed.filter_map(|(i, _)| catalog.devices.get(i));
        specs.filter(|s| s.window).map(key).collect()
    }

    /// 接通情况变了的那几组按新节拍干。
    pub(super) fn relink(&mut self, catalog: &Catalog, before: &BTreeSet<String>) {
        for spec in catalog.devices.iter().filter(|d| d.window) {
            let key = key(spec);
            if before.contains(&key) == self.linked.contains(&key)
                || self.cards.card(&key).is_none()
            {
                continue;
            }
            let id = GroupId {
                model: spec.model.clone(),
                recipe: spec.recipe.id,
            };
            let recipe = self.tuned(spec);
            self.line.retune(&id, &recipe, 0);
        }
    }
}
