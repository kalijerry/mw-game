//! 从 `run` 拆出：`divide`、`reconcile`、`thaw_later`。

use super::*;

impl Fleet {
    /// 物理那边已经断开，方块这边照着分。
    pub(super) fn divide(
        &mut self,
        spaces: &mut Spaces,
        key: SpaceKey,
        into: Body,
    ) -> Option<SpaceKey> {
        let b = self.berths.get(&key)?;
        let (heading, core, loose) = (b.heading, b.core, b.loose);
        let grid_cells: std::collections::BTreeSet<Cell3> =
            self.physics.grid(into)?.iter().map(|(c, _)| c).collect();
        let cells: Vec<BlockPos> = grid_cells.iter().map(|&c| pos(heading.back(c))).collect();
        let (new, _) = spaces.split(key, &cells).ok()?;
        self.on_armor_split(key, new, &grid_cells);
        let core = core.filter(|c| cells.contains(c));
        let before = heading.to_space(&self.physics.pose(into)?);
        let berth = Berth {
            state: State::Live(into),
            heading,
            core,
            loose,
            bounds: ([0; 3], [0; 3]),
            before,
        };
        self.berths.insert(new, berth);
        if core.is_some() {
            if let Some(b) = self.berths.get_mut(&key) {
                b.core = None;
            }
        }
        Some(new)
    }

    /// 两边以物理为准对一遍：物理里没有的格子算掉了，再重算范围。
    pub(super) fn reconcile(
        &mut self,
        spaces: &mut Spaces,
        catalog: &Catalog,
        key: SpaceKey,
        out: &mut Outcome,
    ) {
        let (Some(b), Some(space)) = (self.berths.get_mut(&key), spaces.get_mut(key)) else {
            return;
        };
        let State::Live(id) = b.state else { return };
        let Some(grid) = self.physics.grid(id) else {
            return;
        };
        let pose = self.physics.pose(id).map(|p| b.heading.to_space(&p));
        for (p, block) in space.cells() {
            if grid.get(b.heading.turn(cell(p))).is_none() {
                space.set(p, AIR);
                let mid = cell(p).map(|v| f64::from(v) + 0.5);
                let at = pose.map_or(mid, |q| q.point_out(mid));
                out.lost.push(Lost {
                    block,
                    at,
                    from: (key, p),
                });
            }
        }
        b.core = b.core.filter(|c| catalog.is_core(space.get(*c)));
        b.bounds = bounds(space);
    }

    /// 放进一辆冻结着的，下一次推进时按加载情况解冻。读档用。
    pub(crate) fn thaw_later(
        &mut self,
        key: SpaceKey,
        heading: Heading,
        core: Option<BlockPos>,
        loose: bool,
        bounds: (Cell3, Cell3),
        (pose, memory): (Pose, mw_vehicle::Memory),
    ) {
        let berth = Berth {
            state: State::Frozen(pose, memory),
            heading,
            core,
            loose,
            bounds,
            before: pose,
        };
        self.berths.insert(key, berth);
    }
}
