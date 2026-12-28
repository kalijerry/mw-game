//! 在已经出发的载具上布景：改一格方块，以及关掉当前维度的行星重力。测试用。

use super::Scene;
use crate::authority::exec_deck_drops::change_craft;
use anyhow::Result;
use mw_coord::Coord;
use mw_physics::UniformGravity;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;

impl Scene<'_> {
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
