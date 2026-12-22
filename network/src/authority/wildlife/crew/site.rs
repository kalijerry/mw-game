//! 工程单位动手改一格：核对权限与方块，算好工程仓的存取，地形和工程仓一起提交。

use super::Ground;
use crate::authority::command::chunk_of_block;
use crate::authority::exec_blocks::inside;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use anyhow::Result;
use mw_crew::{Outcome, Site, Stall, Task};
use mw_mod_containers::{supply_stage, ContainersStage};
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, AIR};

/// 一名玩家的工地。日志写不进去时记下错误并停手，任务留在队里。
pub(super) struct Yard<'a> {
    st: &'a mut AuthorityState,
    player: PlayerId,
    depot: [i32; 3],
    material: Option<BlockId>,
    ground: &'a Ground,
    error: Option<anyhow::Error>,
}

impl<'a> Yard<'a> {
    pub(super) fn new(
        st: &'a mut AuthorityState,
        player: PlayerId,
        depot: [i32; 3],
        material: Option<BlockId>,
        ground: &'a Ground,
    ) -> Self {
        Self {
            st,
            player,
            depot,
            material,
            ground,
            error: None,
        }
    }

    /// 交出途中遇到的错误。
    pub(super) fn finish(self) -> Result<()> {
        self.error.map_or(Ok(()), Err)
    }

    fn creative(&self) -> bool {
        let core = self.st.players.core(self.player);
        core.is_some_and(|c| c.mode == Mode::Creative)
    }

    /// 这一格上记着东西：箱子、锁、弃置点，或装着料的库网设备。
    fn holds_state(&mut self, pos: [i32; 3]) -> bool {
        let boxes = &self.st.chests.containers;
        boxes.get(pos).is_some()
            || boxes.locks.get(pos).is_some()
            || boxes.disposals.get(pos).is_some()
            || self.st.factory.as_mut().is_some_and(|f| f.vault_holds(pos))
    }

    fn dig(&mut self, pos: [i32; 3], now: BlockId) -> Outcome {
        if !self.ground.is_plain(now) {
            return Outcome::Skip;
        }
        let mut boxes = ContainersStage::default();
        if !self.creative() {
            let spoil = self.st.block_table.spec(now).map_or(vec![], |s| s.drops);
            if !spoil.is_empty() {
                match supply_stage(&self.st.chests.containers, self.depot, &spoil, None) {
                    Some(stage) => boxes = stage,
                    None => return Outcome::Stall(Stall::DepotFull),
                }
            }
        }
        self.write(pos, AIR, boxes)
    }

    fn fill(&mut self, pos: [i32; 3], now: BlockId) -> Outcome {
        let cell = BlockPos::new(pos[0], pos[1], pos[2]);
        let mut players = self.st.online_positions();
        let dims = &self.st.dims;
        players.retain(|(p, _)| dims.current(*p).dim == self.st.cur_dim);
        if !self.ground.gives_way(now) || inside(&players, cell) > 0 {
            return Outcome::Skip;
        }
        let none = Outcome::Stall(Stall::NoMaterial);
        let Some(block) = self.material else {
            return none;
        };
        let mut boxes = ContainersStage::default();
        if !self.creative() {
            let name = self.st.block_names.get(block.0 as usize);
            let items = self.st.players.registry();
            let item = name.and_then(|n| mw_sandbox::mapping::item_for_block(items, n));
            let taken = item
                .and_then(|i| supply_stage(&self.st.chests.containers, self.depot, &[], Some(&i)));
            match taken {
                Some(stage) => boxes = stage,
                None => return none,
            }
        }
        self.write(pos, block, boxes)
    }

    fn write(&mut self, pos: [i32; 3], block: BlockId, boxes: ContainersStage) -> Outcome {
        match self.st.land_bulk_with(&group(&[(pos, block)]), boxes) {
            Ok(true) => Outcome::Done,
            Ok(false) => Outcome::Skip,
            Err(e) => {
                self.error = Some(e);
                Outcome::Unloaded
            }
        }
    }
}

impl Site for Yard<'_> {
    fn work(&mut self, task: Task) -> Outcome {
        if self.error.is_some() {
            return Outcome::Unloaded;
        }
        let Some(now) = self.st.block_at(task.pos) else {
            return Outcome::Unloaded;
        };
        let chunk = chunk_of_block(&task.pos);
        if !self.st.grants.owns(self.player, chunk) || self.holds_state(task.pos) {
            return Outcome::Skip;
        }
        if task.fill {
            self.fill(task.pos, now)
        } else {
            self.dig(task.pos, now)
        }
    }

    fn standable(&self, [x, y, z]: [i32; 3]) -> bool {
        let solid = |y| Some(self.st.block_table.is_solid(self.st.block_at([x, y, z])?));
        solid(y - 1) == Some(true) && solid(y) == Some(false) && solid(y + 1) == Some(false)
    }
}
