//! 载具上的布景：让摆好的方块出发、整辆拿掉、改车上一格，以及关掉当前维度的行星重力。

use super::Scene;
use crate::authority::decks::Land;
use crate::authority::exec_deck_drops::change_craft;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use anyhow::{anyhow, Context};
use mw_coord::Coord;
use mw_fleet::Fleet;
use mw_physics::UniformGravity;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::collections::BTreeSet;

impl Scene<'_> {
    /// 让和驾驶座 `core` 连着的方块出发成一辆载具，没有人坐上去。返回载具编号。
    ///
    /// 只给不带内容的船和车用：有箱子之类的格子会随方块一起搬走，但不记停工名单。
    pub fn launch_craft(&mut self, core: [Coord; 3]) -> Result<u32> {
        self.land()?;
        let st = &mut *self.st;
        let core = BlockPos::new(core[0], core[1], core[2]);
        let catalog = &st.dim.decks.ready(&st.catalog.block_names)?.catalog;
        let (_, terrain) = (st.dim.world)
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let cells = Fleet::reach(&Land(terrain), catalog, core, &|_, _| false)?;
        let around: BTreeSet<_> = cells
            .iter()
            .flat_map(|p| (0..8).map(|i| p.offset([0, 1, 2].map(|k| (i >> k & 1) * 2 - 1)).chunk()))
            .collect();
        for &chunk in &around {
            st.ensure_resident(chunk)?;
        }
        let mut world = st.piece_of_world(&around)?;
        let (yard, spaces) = st.decks.parts().context("fleet missing")?;
        let from = (core, yard.catalog.ahead(world.block_or_air(core)));
        let (key, moved) =
            yard.fleet
                .launch(&mut world, spaces, &yard.catalog, from, &|_, _| false)?;
        st.commit_landed(None, &world, &moved, 0)?;
        Ok(key.0)
    }

    /// 拿掉位置落在水平范围 `lo..=hi`（x、z）里的全部载具，方块不放回世界。
    pub fn scrap_craft(&mut self, lo: [Coord; 2], hi: [Coord; 2]) -> Result<usize> {
        self.land()?;
        self.st.dim.decks.ready(&self.st.catalog.block_names)?;
        let (yard, spaces) = self
            .st
            .decks
            .parts()
            .ok_or_else(|| anyhow!("fleet missing"))?;
        let inside = |at: [f64; 3]| {
            let at = [at[0], at[2]].map(|v| v.floor() as Coord);
            (0..2).all(|i| (lo[i]..=hi[i]).contains(&at[i]))
        };
        let gone: Vec<SpaceKey> = yard
            .fleet
            .keys()
            .filter(|&k| yard.fleet.pose(k).is_some_and(|p| inside(p.at)))
            .collect();
        for &key in &gone {
            yard.fleet.scrap(spaces, key);
            yard.drivers.remove(&key);
        }
        self.st
            .commit_decks(None, &Default::default(), Vec::new())?;
        self.st.sync_aboard()?;
        Ok(gone.len())
    }

    /// 改载具 `key` 的一格，和玩家在车上挖放走同一处：车重算外形，重力方块重新判定。
    pub fn put_aboard(&mut self, key: u32, cell: [Coord; 3], name: &str) -> Result<()> {
        self.land()?;
        let id = self.named(name)?;
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        change_craft(self.st, SpaceKey(key), at, id)?;
        self.st
            .commit_decks(None, &Default::default(), Vec::new())?;
        self.st.sync_aboard()?;
        Ok(())
    }

    /// 当前维度从此没有行星重力。
    pub fn weightless(&mut self) {
        let dim = self.st.route.cur_dim.as_str().to_owned();
        self.st.set_dimension_gravity(dim, UniformGravity::zero());
    }
}
