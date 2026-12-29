//! 附着空间（大环/载具/船舱）掉落物碰撞解析、坐标换算与跨空间拾取校验。

use super::block_table::BlockTable;
use super::decks::Decks;
use super::drop_field::walk_cell_boxes;
use crate::coords::to_mm;
use mw_mod_drops::{CellBox, DropEnv, DropLocation, Field, SpaceResolver};
use mw_motion::Time;
use mw_physics::{frame_sample_for_placed, FrameSample, DEFAULT_BASE_GRAVITY};
use mw_ring::RingShape;
use mw_space_store::{Snapshot, SpaceKey};
use mw_space_walk::{decode_ring_state, ring_drop_gravity, ring_shape_of, Ring, RING_VACUUM_TAG};
use mw_world::{BlockAccess, BlockId, BlockPos, Coord};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[cfg(test)]
mod forge_tests;
mod pickup;

pub(super) use pickup::plan_pickup;

/// 单个附着空间的只读体素快照。
struct SpaceCellField {
    cells: Snapshot,
    table: Arc<BlockTable>,
}

impl SpaceCellField {
    fn at(&self, [x, y, z]: [Coord; 3]) -> BlockId {
        self.cells.get(BlockPos::new(x, y, z))
    }
}

struct SnapshotView<'a>(&'a Snapshot);

impl BlockAccess for SnapshotView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.0.get(pos))
    }
}

impl Field for SpaceCellField {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        self.table.is_solid(self.at(cell))
    }

    fn boxes(&self, cell: [Coord; 3]) -> Option<Vec<CellBox>> {
        walk_cell_boxes(&self.table, &SnapshotView(&self.cells), self.at(cell), cell)
    }

    fn wet(&self, cell: [Coord; 3]) -> bool {
        super::drop_field::fluid::is_wet(&self.table, self.at(cell))
    }

    fn flow(&self, cell: [Coord; 3]) -> [f32; 2] {
        super::drop_field::fluid::cell_flow(&SnapshotView(&self.cells), &self.table, cell)
    }

    fn fluid_surface_y(&self, cell: [Coord; 3]) -> Option<f64> {
        super::drop_field::fluid::cell_surface_y(&SnapshotView(&self.cells), &self.table, cell)
    }
}

enum CachedMotion {
    Ring(Ring, RingShape, f64),
    Craft(FrameSample),
}

struct CachedSpace {
    field: Arc<SpaceCellField>,
    gravity_outer: [f64; 3],
    motion: CachedMotion,
}

struct SpaceDropsState {
    spaces: BTreeMap<(String, u32), CachedSpace>,
    dim: String,
    dim_gravity: [f64; 3],
}

/// 按维度与空间编号解析舱内碰撞面与参考系加速度。
#[derive(Clone)]
pub(in crate::authority) struct ServerSpaceDrops(Arc<RwLock<SpaceDropsState>>);

impl Default for ServerSpaceDrops {
    fn default() -> Self {
        Self(Arc::new(RwLock::new(SpaceDropsState {
            spaces: BTreeMap::new(),
            dim: mw_mod_drops::DEFAULT_DIM.to_owned(),
            dim_gravity: [0.0, -DEFAULT_BASE_GRAVITY, 0.0],
        })))
    }
}

impl ServerSpaceDrops {
    /// 同步本宿主外层维度标识（供 `mw-mod-drops` 统一归属与运动分派）。
    pub(in crate::authority) fn set_dim(&self, dim: impl Into<String>) {
        if let Ok(mut state) = self.0.write() {
            state.dim = dim.into();
        }
    }

    /// 同步本维度普通世界外层重力加速度（供 `mw-mod-drops` 统一采样）。
    pub(in crate::authority) fn set_dim_gravity(&self, accel: [f64; 3]) {
        if let Ok(mut state) = self.0.write() {
            state.dim_gravity = accel;
        }
    }

    /// 同步本维度当前全部活跃附着空间（供舱内掉落物推进前读取）。
    pub(super) fn sync(
        &self,
        dim: &str,
        decks: &Decks,
        table: &Arc<BlockTable>,
        now_ms: u64,
        locations: impl IntoIterator<Item = DropLocation>,
    ) {
        let mut wanted = BTreeMap::<u32, ()>::new();
        for loc in locations {
            if loc.dim == dim {
                if let Some(id) = loc.space {
                    wanted.insert(id, ());
                }
            }
        }
        let Ok(mut state) = self.0.write() else {
            return;
        };
        let g = decks.dim_gravity_accel();
        let base_g = decks.dim_gravity().magnitude();
        state.dim = dim.to_owned();
        state.dim_gravity = g;
        let map = &mut state.spaces;
        map.retain(|(d, id), _| d != dim || wanted.contains_key(id));
        for id in wanted.into_keys() {
            let Some(deck) = decks.at(id, now_ms) else {
                map.remove(&(dim.to_owned(), id));
                continue;
            };
            // 每一步都走到这里，大环有十几万格，不能逐格抄。
            let cells = deck.space.snapshot();
            let (gravity_outer, motion) = if let Some((&ring, space)) = decks.ring(SpaceKey(id)) {
                let own = decks.ring_owned(SpaceKey(id));
                let vac = !own
                    && (decks.ring_vacuum(SpaceKey(id))
                        || decode_ring_state(space.note())
                            .is_ok_and(|s| s.extensions.iter().any(|l| l == RING_VACUUM_TAG)));
                let r = ring_drop_gravity(own, vac, base_g);
                let outer = if !own && !vac { g } else { r.outer };
                let shape = ring_shape_of(space);
                (outer, CachedMotion::Ring(ring, shape, r.deck_pull))
            } else {
                let sample = decks.craft_sample(id).unwrap_or_else(|| {
                    frame_sample_for_placed(now_ms, &deck.placed, g, [0.0; 3], [0.0; 3])
                });
                (g, CachedMotion::Craft(sample))
            };
            map.insert(
                (dim.to_owned(), id),
                CachedSpace {
                    field: Arc::new(SpaceCellField {
                        cells,
                        table: Arc::clone(table),
                    }),
                    gravity_outer,
                    motion,
                },
            );
        }
    }
}

impl SpaceResolver for ServerSpaceDrops {
    fn resolve(&self, loc: &DropLocation, now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        let space_id = loc.space?;
        let state = self.0.read().ok()?;
        let cached = state.spaces.get(&(loc.dim.clone(), space_id))?;
        let env = match cached.motion {
            CachedMotion::Ring(ring, shape, pull) => {
                let time = Time::from_ms(i64::try_from(now_ms).ok()?);
                let (placed, sample) = ring.frame_sample_for(shape, time, cached.gravity_outer)?;
                DropEnv::vacuum(sample)
                    .with_grid(placed.grid)
                    .with_deck_pull(pull)
            }
            CachedMotion::Craft(sample) => DropEnv::vacuum(sample),
        };
        Some((Arc::clone(&cached.field) as Arc<dyn Field>, env))
    }

    fn world_gravity(&self) -> Option<[f64; 3]> {
        self.0.read().ok().map(|s| s.dim_gravity)
    }

    fn world_dim(&self) -> Option<String> {
        self.0.read().ok().map(|s| s.dim.clone())
    }
}

/// 将掉落物局部坐标转换为外层世界毫米坐标（用于兴趣区块与发布归属）。
pub(super) fn outer_pos_mm(
    decks: &Decks,
    dim: &str,
    loc: &DropLocation,
    local_pos: [f64; 3],
    now_ms: u64,
) -> Option<[Coord; 3]> {
    let outer = match loc.space {
        Some(space_id) if loc.dim == dim => {
            let deck = decks.at(space_id, now_ms)?;
            deck.placed.point_out(local_pos)
        }
        Some(_) => return None,
        None => local_pos,
    };
    to_mm(outer)
}

/// 计算局部浮点坐标到毫米整数坐标。
pub(super) fn local_pos_mm(pos: [f64; 3]) -> Option<[Coord; 3]> {
    to_mm(pos)
}
