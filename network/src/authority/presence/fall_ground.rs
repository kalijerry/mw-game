//! 落脚处的方块效果：草垛减伤、踩坏耕地。

use crate::authority::act_terrain::LocalTerrain;
use crate::authority::state::AuthorityState;
use mw_mod_terrain::TerrainRead;
use mw_world::Coord;

impl AuthorityState {
    pub(super) fn on_hay_bale(&self, feet: [f64; 3]) -> bool {
        let Ok(snap) = self.terrain_snapshot() else {
            return false;
        };
        let cell = |y: f64| {
            [
                feet[0].floor() as Coord,
                y.floor() as Coord,
                feet[2].floor() as Coord,
            ]
        };
        let lo = cell(feet[1] - 1.0);
        let hi = cell(feet[1]);
        let terrain =
            LocalTerrain::gather(snap, &self.catalog.block_table, &self.chunk_revs, lo, hi);
        [lo, hi].into_iter().any(|at| {
            terrain
                .block(at)
                .and_then(|id| self.catalog.block_names.get(id.0 as usize))
                .is_some_and(|n| n == mw_sandbox::camping::HAY_BALE)
        })
    }

    pub(super) fn trample_under_feet(&mut self, feet: [f64; 3]) {
        let under = [
            feet[0].floor() as Coord,
            (feet[1] - 0.1).floor() as Coord,
            feet[2].floor() as Coord,
        ];
        let edits = {
            let (Ok(blocks), Ok(snap)) = (self.physics_blocks(), self.terrain_snapshot()) else {
                return;
            };
            let view = crate::authority::wildlife::physics_view::Cells {
                terrain: snap,
                blocks: &blocks,
            };
            mw_mod_voxel_sim::trample_farmland(&view, under)
        };
        if let Some(sets) = edits {
            let grouped = crate::authority::terrain::bulk::group(&sets);
            if let Err(e) = self.land_bulk(&grouped) {
                eprintln!("farmland trample skipped: {e:#}");
            }
        }
    }
}
