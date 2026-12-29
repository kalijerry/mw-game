//! 停在或开在水里的船：哪些舱格是干的。主世界的水方块在船舱那里仍然在，
//! 画水面、准星、舀水和水下的画面都要避开。规则和增量算法在 [`mw_fleet::DryMap`]。
use crate::game::VoxelGame;
use crate::spaces::{draw::placement, SpaceHost};
use glam::DVec3;
use mw_fleet::DryMap;
use mw_scene::voxel::{DryHull, PlacedHull};
use mw_space_store::{Snapshot, SpaceKey};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

/// 进水超过这么多就不算干，舱里照常画水。
const DAMP: f32 = 0.02;

/// 一辆载具上次看到的方块、增量维护的干格子，和交给画面的那份（一格都没有时为 `None`）。
struct Known {
    seen: Snapshot,
    map: DryMap,
    hull: Option<Arc<DryHull>>,
}

/// 每辆载具的干格子，方块动过才更新。
#[derive(Default)]
pub(super) struct Hulls(RefCell<BTreeMap<SpaceKey, Known>>);

fn shape(map: &DryMap) -> Option<Arc<DryHull>> {
    DryHull::new(&map.cells()).map(Arc::new)
}

impl SpaceHost {
    fn dry_hulls(&self) -> Vec<PlacedHull> {
        let Some(yard) = self.yard.as_ref() else {
            return Vec::new();
        };
        let mut known = yard.hulls.0.borrow_mut();
        known.retain(|key, _| yard.fleet.pose(*key).is_some());
        let dry = yard.fleet.keys().filter_map(|key| {
            let (pose, space) = (yard.fleet.shown(key)?, self.spaces.get(key)?);
            let now = space.snapshot();
            let known = known
                .entry(key)
                .and_modify(|k| {
                    if !k.seen.same(&now) {
                        if k.map.update(space, &yard.catalog, &now.changed(&k.seen)) {
                            k.hull = shape(&k.map);
                        }
                        k.seen = space.snapshot();
                    }
                })
                .or_insert_with(|| {
                    let map = DryMap::new(space, &yard.catalog);
                    let hull = shape(&map);
                    let seen = space.snapshot();
                    Known { seen, map, hull }
                });
            let hull = known.hull.clone()?;
            // 联机时离得远的船还没有状态，按没进水算。
            let flood = yard.fleet.status(key).map_or(0., |s| s.flood);
            (flood <= DAMP).then(|| PlacedHull {
                place: placement(&pose),
                hull,
            })
        });
        dry.collect()
    }
}

impl VoxelGame {
    /// 这一刻没进水的船舱，外面的水不该画进去。
    #[must_use]
    pub fn dry_hulls(&self) -> Vec<PlacedHull> {
        self.dim.spaces.dry_hulls()
    }

    /// 世界里的一点是不是在没进水的船舱里：那里就算有水方块，也当没有。
    #[must_use]
    pub fn in_dry_hull(&self, at: DVec3) -> bool {
        self.dry_hulls().iter().any(|h| h.contains(at))
    }
}
