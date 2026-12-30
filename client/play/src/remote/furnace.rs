//! 联机熔炉：服务端的熔炉内容与燃烧状态装进本机同一位置的熔炉，窗口读的是这份副本。

use crate::furnaces::Furnace;
use crate::VoxelGame;
use mw_mod_containers::Containers;
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 这一格是不是熔炉方块。联机时窗口内容到了，据此选装箱子还是装熔炉。
    pub fn is_furnace_block(&self, pos: BlockPos) -> bool {
        let blocks = crate::furnaces::furnace_blocks(&*self.registry);
        self.window_block(pos).is_some_and(|b| blocks.contains(&b))
    }

    /// 联机时本机不跑模拟，窗口开着的熔炉按同一条规则往前推 `dt_ms` 毫秒，量表才会走动；
    /// 服务端内容隔一阵再来，以它为准。
    pub fn step_remote_furnace(&mut self, pos: BlockPos, dt_ms: u64) {
        let Some(shared) = self.furnace_at(pos) else {
            return;
        };
        let kind = self
            .window_block(pos)
            .and_then(|id| self.registry.def(id))
            .and_then(|d| mw_mod_containers::FurnaceKind::from_block_name(&d.name))
            .unwrap_or_default();
        let base = &self.dim.simulation.state().base;
        let scaled = dt_ms.saturating_mul(kind.fuel_rate());
        shared
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .step(&base.items, &base.recipes, scaled);
    }

    /// 把服务端 `furnaces` v2 编码里 `pos` 处的熔炉装进本机同一位置的熔炉：四格内容与燃烧状态
    /// 整个换成服务端的。编码无法解码、该处没有熔炉或本机那一格不是熔炉时返回错误，本机熔炉保持原样。
    pub fn install_remote_furnace(&mut self, pos: BlockPos, data: &[u8]) -> Result<(), String> {
        let mut contents = Containers::new(self.chests().items().clone());
        contents.decode_furnaces(data)?;
        let remote = contents
            .get([pos.x, pos.y, pos.z])
            .filter(|c| c.is_furnace())
            .ok_or_else(|| "该处没有熔炉".to_string())?;
        let burn = remote.burn().cloned().unwrap_or_default();
        let mut next = Furnace::new();
        for (i, stack) in remote.slots().iter().enumerate() {
            next.set_slot(i, *stack, u32::MAX);
        }
        next.fuel_left_ms = burn.fuel_left_ms;
        next.fuel_max_ms = burn.fuel_max_ms;
        next.progress_ms = burn.progress_ms;
        next.duration_ms = burn.duration_ms;
        next.active_recipe = burn.recipe;
        if !self.is_furnace_block(pos) {
            return Err("该处不是熔炉".into());
        }
        // 联机局没有可编辑的模拟器，收到权威内容时才建窗口副本。
        if let Some(life) = &mut self.remote_life {
            if life.furnace.as_ref().is_none_or(|(at, _)| *at != pos) {
                let cell = crate::furnaces::FurnaceCell::new(Furnace::new(), &Default::default());
                life.furnace = Some((pos, cell));
            }
        }
        let shared = self
            .furnace_at(pos)
            .ok_or_else(|| "该处不是熔炉".to_string())?;
        *shared.write().unwrap_or_else(|e| e.into_inner()) = next;
        Ok(())
    }
}

impl crate::remote_life::RemoteLife {
    /// 区块撤权后丢掉它里面的窗口副本。
    pub(crate) fn forget_windows(&mut self, pos: mw_world::ChunkPos) {
        if self
            .chest
            .as_ref()
            .is_some_and(|(at, _, _)| at.chunk() == pos)
        {
            self.chest = None;
        }
        if self
            .furnace
            .as_ref()
            .is_some_and(|(at, _)| at.chunk() == pos)
        {
            self.furnace = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Chunk;

    #[test]
    fn a_remote_game_opens_steps_and_forgets_a_furnace() {
        let mut game = super::super::tests::remote();
        let items = game.chests().items().clone();
        let at = BlockPos::new(1, 2, 3);
        let mut chunk = Chunk::default();
        chunk.set(at.local(), game.registry.lookup("base:furnace").unwrap());
        game.apply_remote_chunk(at.chunk(), chunk);
        assert!(game.furnace_at(at).is_none(), "内容没到");
        let mut all = Containers::new(items.clone());
        let mut slots = vec![None; mw_mod_containers::FURNACE_SLOTS];
        let coal = items.id("coal").unwrap();
        slots[0] = Some(mw_items::ItemStack::new(coal, 2));
        let burn = Default::default();
        all.insert(
            [1, 2, 3],
            mw_mod_containers::Chest::furnace(slots, burn, items),
        );
        let data = all.encode_furnaces().unwrap();
        game.install_remote_furnace(at, &data).unwrap();
        let opened = game.furnace_at(at).unwrap();
        assert_eq!(opened.read().unwrap().slot(0).unwrap().count, 2);
        game.step_remote_furnace(at, 50);
        game.revoke_remote_scene(at.chunk());
        assert!(game.furnace_at(at).is_none(), "撤权后不能读到旧副本");
    }
}
