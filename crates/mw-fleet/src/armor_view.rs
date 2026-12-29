//! 给画面读装甲：损伤换回附着空间坐标，裂开和受损的接缝落到具体的格子上。
//!
//! 要重新编译一遍接缝拓扑，调用方只在损伤修订号变了时调。

use crate::armor_fit::armor_budget;
use crate::catalog::Catalog;
use crate::fleet::Fleet;
use mw_armor::{compile_topology, ArmorState, CellDamage, SeamId};
use mw_space_store::{Space, SpaceKey};

/// 一条出了毛病的接缝，坐标都在附着空间里。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeamMark {
    /// 接缝编号。
    pub seam: SeamId,
    /// 接缝一侧的格。
    pub cell: [i32; 3],
    /// 这块板朝外的方向。
    pub normal: [i8; 3],
}

/// 画一辆载具装甲损伤要的东西。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorView {
    /// 格子坐标换到附着空间的损伤。
    pub state: ArmorState,
    /// 裂开或受损的接缝。
    pub seams: Vec<SeamMark>,
}

impl Fleet {
    /// 一辆载具现在的装甲损伤，没有钢板或还完好返回 `None`。
    #[must_use]
    pub fn armor_view(&self, key: SpaceKey, space: &Space, catalog: &Catalog) -> Option<ArmorView> {
        let state = self.armor_state(key).filter(|s| !s.is_clean())?;
        let heading = self.heading(key)?;
        let inputs = catalog.hull_layout(space.cells().into_iter(), heading);
        let topo = compile_topology(&inputs, &armor_budget(inputs.len())).ok()?;
        let hurt = state
            .severed_seams()
            .iter()
            .copied()
            .chain(state.seam_damages().keys().copied());
        let mut seams: Vec<SeamMark> = hurt
            .filter_map(|seam| {
                let edge = topo.seam(seam)?;
                let at = inputs.binary_search_by_key(&edge.cell_a, |c| c.cell).ok()?;
                Some(SeamMark {
                    seam,
                    cell: heading.back(edge.cell_a),
                    normal: heading.back_dir(inputs.get(at)?.plate_normal),
                })
            })
            .collect();
        seams.sort_unstable_by_key(|m| m.seam);
        seams.dedup_by_key(|m| m.seam);
        let state = state.map_cells(|cell, dmg| {
            let normal_offset = heading.back_offset(dmg.normal_offset);
            (
                heading.back(cell),
                CellDamage {
                    normal_offset,
                    ..*dmg
                },
            )
        });
        Some(ArmorView { state, seams })
    }
}
