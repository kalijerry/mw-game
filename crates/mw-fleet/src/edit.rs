//! 人站在载具上挖一格、放一格：方块已经改了，让物理跟上。
use crate::catalog::Catalog;
use crate::fleet::{Fleet, State};
use crate::ground::cell;
use crate::launch::bounds;
use crate::run::Outcome;
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_vehicle::{Event, DIRS};
use mw_world::BlockPos;

impl Fleet {
    /// 空间里的 `at` 已经由宿主改过，重算重量和外形；挖断时分成两辆。
    ///
    /// 返回 `None` 表示改完太大，或载具正冻结着，宿主要把那一格改回去。
    pub fn edited(
        &mut self,
        spaces: &mut Spaces,
        catalog: &Catalog,
        key: SpaceKey,
        at: BlockPos,
    ) -> Option<Outcome> {
        let b = self.berths.get(&key)?;
        let State::Live(id) = b.state else {
            return None;
        };
        let space = spaces.get(key)?;
        let block = space.get(at);
        let local = cell(at);
        let turned = b.heading.turn(local);
        // 钢板和六邻格决定装甲拓扑。空间已改过，旧钢板从上次编译的条带认。
        let refit = catalog.hull_plate(block).is_some()
            || self
                .physics
                .of(id)?
                .physics
                .armor_topology(id.craft)
                .is_some_and(|topo| {
                    topo.strip_at(turned).is_some()
                        || DIRS
                            .iter()
                            .any(|&d| catalog.hull_plate(space.get(at.offset(d))).is_some())
                });
        let events: Vec<Event> = self.physics.edit(id, turned, catalog.cell(block)).ok()?;
        let mut out = Outcome::default();
        if refit {
            self.fitted.remove(&key);
        }
        self.apply(spaces, catalog, (id.region, &events), &mut out);
        if let (Some(b), Some(space)) = (self.berths.get_mut(&key), spaces.get(key)) {
            b.core = b.core.filter(|c| catalog.is_core(space.get(*c)));
            // 分裂和碎裂由 apply 对齐两侧范围；普通放置只需扩张，拆除边缘才可能缩小。
            if events.is_empty() {
                let (lo, hi) = b.bounds;
                if block != mw_world::AIR {
                    b.bounds = (
                        std::array::from_fn(|i| lo[i].min(local[i])),
                        std::array::from_fn(|i| hi[i].max(local[i])),
                    );
                } else if may_shrink(space, at, lo, hi) {
                    b.bounds = bounds(space);
                }
            }
        }
        Some(out)
    }
}

/// 拆掉边界格后，若同一面上还有相邻方块，这个方向的边界一定没变。
fn may_shrink(space: &Space, at: BlockPos, lo: mw_vehicle::Cell3, hi: mw_vehicle::Cell3) -> bool {
    let p = cell(at);
    (0..3).any(|i| {
        (p[i] == lo[i] || p[i] == hi[i])
            && !DIRS
                .into_iter()
                .any(|d| d[i] == 0 && space.get(at.offset(d)) != mw_world::AIR)
    })
}
