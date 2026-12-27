//! 哪些机台收得到工艺库下发的卡。
//!
//! 按台算：挨着工艺库或接通的数据线的那台用卡，漏接的照没卡跑。

use std::collections::{BTreeMap, BTreeSet};

use mw_plant_parts::Module;
use mw_world::BlockPos;

use super::Hall;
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
    fn cells_named(&self, catalog: &Catalog, name: &str) -> BTreeSet<BlockPos> {
        let named =
            |b| matches!(catalog.part(b), Some(Part::Module(Module::Stage(s))) if s == name);
        let pieces = self.pieces.iter().filter(|(_, &b)| named(b));
        pieces.map(|(&p, _)| p).collect()
    }

    /// 厂房里有没有工艺库。
    pub(crate) fn has_library(&self, catalog: &Catalog) -> bool {
        !self.cells_named(catalog, LIBRARY).is_empty()
    }

    /// 这些开得了工的机台里，哪几台接到了工艺库。
    pub(super) fn linked_devices(
        &self,
        catalog: &Catalog,
        devices: &BTreeMap<BlockPos, usize>,
    ) -> BTreeSet<BlockPos> {
        let lines = self.cells_named(catalog, DATA_LINE);
        let reached =
            mw_process_window::connected(&self.cells_named(catalog, LIBRARY), &lines, near);
        let touches = |pos: &BlockPos| {
            let span = self.pieces.get(pos).and_then(|b| catalog.spans.get(b));
            let span = span.copied().unwrap_or_default();
            let mut cells = span.covered(*pos);
            cells.any(|c| near(c).iter().any(|n| reached.contains(n)))
        };
        devices.keys().copied().filter(|p| touches(p)).collect()
    }
}
