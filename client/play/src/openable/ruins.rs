//! 地下遗迹在单机宿主里的接线：开宝箱时装入内容并换成普通箱子，封门需用对应能级切割工具打开。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_ruins::world_deep_ruins::cut_door;
use mw_ruins::{home_chest_loot, CHEST_BLOCK};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};
use mw_worldgen::terrain::LayeredTerrain;

impl VoxelGame {
    /// 右键点的是遗迹宝箱时，原地换成装好东西的普通箱子。返回是否换了；之后照常开箱子窗口。
    pub(crate) fn unseal_ruin_chest(&mut self, pos: BlockPos) -> bool {
        let sealed = self.registry.lookup(CHEST_BLOCK);
        if sealed.is_none() || self.dim.streamer.world().block(pos) != sealed {
            return false;
        }
        let Some(chest) = self.registry.lookup("base:chest") else {
            return false;
        };
        let at = [pos.x, pos.y, pos.z].map(i64::from);
        let loot = home_chest_loot(self.seed(), &LayeredTerrain::default(), at);
        if self.set_block(pos, chest).is_none() {
            return false;
        }
        let Some(shared) = self.chest_at(pos) else {
            return true;
        };
        let mut slots = shared.write().unwrap_or_else(|e| e.into_inner());
        let items = self.chests().items().clone();
        for (slot, stack) in loot.iter().enumerate() {
            if let Some(item) = items.id(stack.item) {
                // 隔一格放一样，打开时看得清。
                slots.set_slot(slot * 2, Some(mw_items::ItemStack::new(item, stack.count)));
            }
        }
        true
    }

    /// 右键点的是遗迹封门时，检查主手切割工具能级：够就切开为空气，不够就提示所需能级。
    pub(crate) fn use_ruin_door(
        &mut self,
        pos: BlockPos,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let Some(name) = self
            .dim
            .streamer
            .world()
            .block(pos)
            .and_then(|id| self.registry.def(id))
            .map(|d| d.name.clone())
        else {
            return false;
        };
        let held = survival
            .and_then(|s| Some(s.items.get(s.inv.held()?.item).key.as_str()))
            .unwrap_or("");
        let Some(res) = cut_door(held, &name) else {
            return false;
        };
        match res {
            Ok(()) => {
                if !self.commit_terrain_blocks(&[(pos, AIR)]).is_empty() {
                    self.dim.streamer.mark_interactive(pos);
                    notes.push(crate::i18n::tr("play.ruin.door.opened"));
                }
            }
            Err(mw_ruins::world_deep_ruins::DoorError::NeedLevel(n)) => {
                let level = n.to_string();
                notes.push(crate::i18n::tr_args(
                    "play.ruin.door.need_level",
                    &[("level", &level)],
                ));
            }
            Err(_) => {}
        }
        true
    }
}
