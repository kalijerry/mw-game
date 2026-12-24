//! 漏斗与合成器的容器视图：规则在 `mw_mod_containers`，这里只接本地的箱子和熔炉表。

use crate::base_state::BaseState;
#[cfg(feature = "vault")]
use mw_items::ItemStack;
use mw_mod_containers::crafter::CRAFTER_BLOCK;
use mw_mod_containers::hopper::spout;
#[cfg(feature = "vault")]
use mw_mod_containers::hopper::HopperWorld;
#[cfg(feature = "vault")]
use mw_mod_containers::hopper::{port, Port};
#[cfg(feature = "vault")]
use mw_world::Coord;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, WorldEvent};

/// 容器视图，库网的导入导出口共用。
#[cfg(feature = "vault")]
pub(crate) struct Local<'a> {
    pub(crate) base: &'a mut BaseState,
    pub(crate) world: &'a World,
    pub(crate) registry: &'a dyn BlockRegistry,
}

#[cfg(feature = "vault")]
fn block_pos([x, y, z]: [Coord; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn name_at<'a>(world: &World, registry: &'a dyn BlockRegistry, pos: BlockPos) -> Option<&'a str> {
    Some(registry.def(world.block(pos)?)?.name.as_str())
}

#[cfg(feature = "vault")]
impl Local<'_> {
    fn is_furnace(&self, pos: [Coord; 3]) -> bool {
        self.block_name(pos).and_then(port) == Some(Port::Furnace)
    }
}

#[cfg(feature = "vault")]
impl HopperWorld for Local<'_> {
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
        name_at(self.world, self.registry, block_pos(pos))
    }

    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        if self.is_furnace(pos) {
            let shared = self.base.furnaces.furnace_at(self.world, block_pos(pos))?;
            let furnace = shared.read().ok()?;
            return Some(
                (0..crate::furnaces::FURNACE_SLOTS)
                    .map(|i| furnace.slot(i))
                    .collect(),
            );
        }
        let shared = self.base.chests.chest_at(self.world, block_pos(pos))?;
        let chest = shared.read().ok()?;
        Some(chest.slots.clone())
    }

    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
        if self.is_furnace(pos) {
            let Some(shared) = self.base.furnaces.furnace_at(self.world, block_pos(pos)) else {
                return;
            };
            if let Ok(mut furnace) = shared.write() {
                for (i, s) in slots.into_iter().enumerate() {
                    if furnace.slot(i) != s {
                        let limit = s.map_or(1, |s| self.base.items.max_stack(s.item));
                        furnace.set_slot(i, s, limit);
                    }
                }
            }
            return;
        }
        if let Some(shared) = self.base.chests.chest_at(self.world, block_pos(pos)) {
            if let Ok(mut chest) = shared.write() {
                chest.slots = slots;
            }
        }
    }

    fn allows(&self, hopper: [Coord; 3], target: [Coord; 3]) -> bool {
        let locks = &self.base.locks;
        let owner = locks.get(hopper).map_or(0, |a| a.owner());
        locks.allows(target, owner)
    }
}

/// 新放下的漏斗和合成器立刻建出空容器，没开过窗口也能吸料。
pub(crate) fn on_events(
    base: &mut BaseState,
    world: &World,
    registry: &dyn BlockRegistry,
    events: &[WorldEvent],
) {
    for event in events {
        let WorldEvent::BlockChanged { pos, .. } = *event else {
            continue;
        };
        let name = name_at(world, registry, pos);
        if name.and_then(spout).is_some() || name == Some(CRAFTER_BLOCK) {
            base.chests.chest_at(world, pos);
        }
    }
}
