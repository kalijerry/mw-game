//! 在现成大环上布景：放一座环，往环上摆方块。箱子和机器的内容用返回的坐标去装、去看。

use super::Scene;
use crate::authority::decks::editable_in;
use crate::authority::exec_deck_ring::change;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_fleet::pocket;
use mw_mod_containers::ContainersStage;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;

impl Scene<'_> {
    /// 在 `feet` 北边放一座现成的大环，和 `/ring` 放下的一样，返回它的编号。
    pub fn ring(&mut self, feet: [f64; 3]) -> Result<u32> {
        self.land()?;
        let key = self.st.raise_garden_ring(feet)?;
        self.st
            .commit_decks(None, &Default::default(), Vec::new())?;
        Ok(key.0)
    }

    /// 在大环 `key` 的一格摆方块。返回这一格里的内容记在哪个坐标，
    /// [`Self::fill`]、[`Self::count`] 和 [`Self::factory`] 都认它。
    pub fn put_on_ring(&mut self, key: u32, cell: [Coord; 3], name: &str) -> Result<[Coord; 3]> {
        self.land()?;
        let id = self.named(name)?;
        let key = SpaceKey(key);
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        let space = self.st.decks.ring(key).context("没有这座环")?.1;
        ensure!(editable_in(space, at), "环的边缘和骨架不能改");
        let home = pocket(key, space.wrap().map_or(at, |w| w.fold(at)));
        let home = [home.x, home.y, home.z];
        change(self.st, key, &[(cell, id)])?;
        let mut boxes = ContainersStage::default();
        self.st
            .chests
            .create_placed(&self.st.catalog.block_table, &[(home, id)], &mut boxes)?;
        let parts = self.st.chest_part(&boxes).into_iter().collect();
        self.st.commit_decks(None, &Default::default(), parts)?;
        self.st.dim.chests.commit(boxes, self.st.dim.world.now_ms());
        self.st.sync_aboard()?;
        Ok(home)
    }

    /// 大环 `key` 一格上现在是什么方块，名字和 [`Self::put`] 收的一样。
    pub fn block_on_ring(&mut self, key: u32, cell: [Coord; 3]) -> Result<Option<String>> {
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        let space = self.st.decks.ring(SpaceKey(key)).context("没有这座环")?.1;
        Ok(self
            .st
            .catalog
            .block_names
            .get(space.get(at).0 as usize)
            .cloned())
    }

    /// 载具或大环 `key` 上的一格，里面的东西记在哪个坐标。用法同 [`Self::put_on_ring`] 返回的。
    pub fn aboard(&self, key: u32, cell: [Coord; 3]) -> Result<[Coord; 3]> {
        let key = SpaceKey(key);
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        let space = self.st.decks.at(key.0, self.st.world.now_ms());
        let space = space.context("没有这座载具或大环")?.space;
        let home = pocket(key, space.wrap().map_or(at, |w| w.fold(at)));
        Ok([home.x, home.y, home.z])
    }
}
