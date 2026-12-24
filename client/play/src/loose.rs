//! 世界里掉在地上的物品：把 `mw-drops` 接到方块、机器和玩家上。
//!
//! 生存里挖方块、拆机器都不再直接进背包，而是落成掉落物，玩家走近自动捡起；
//! 背包放不下的留在地上（在附着空间内则留在原空间内）。创造里拆方块没有掉落。

use crate::dropped::Dropped;
use crate::survival::{Bindings, Mode};
use glam::{DVec3, Vec3};
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_drops::{DropLocation, DropsSystem};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::sync::Arc;

/// 世界里全部的掉落物，及其存档。
pub(crate) struct Loose {
    drops: DropsSystem,
    pub(crate) magnet_radius: f32,
}

impl Loose {
    /// 新建一份空的掉落物表。接入物品表只为让域视图能给出稳定键。
    pub(crate) fn open(items: Arc<ItemRegistry>) -> Self {
        Self {
            drops: DropsSystem::default().with_items(items),
            magnet_radius: 0.0,
        }
    }

    /// 给渲染和测试看的全部掉落物。
    pub(crate) fn all(&self) -> &DropsSystem {
        &self.drops
    }

    pub(crate) fn drops_mut(&mut self) -> &mut DropsSystem {
        &mut self.drops
    }

    /// 生存里拆掉一格方块：掉出对应的物品到普通世界（含双份半砖与额外掉落）。创造里没有掉落。
    pub(crate) fn drop_broken(
        &mut self,
        reg: &dyn BlockRegistry,
        items: &ItemRegistry,
        mode: Mode,
        bindings: &Bindings,
        block: BlockId,
        at: BlockPos,
    ) {
        self.drop_broken_in(
            DropLocation::overworld(),
            reg,
            items,
            mode,
            bindings,
            block,
            at,
        );
    }

    /// 生存里在指定附着空间内拆掉一格方块：物品留在原空间局部坐标内，不退回主世界。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn drop_broken_in(
        &mut self,
        loc: DropLocation,
        reg: &dyn BlockRegistry,
        items: &ItemRegistry,
        mode: Mode,
        bindings: &Bindings,
        block: BlockId,
        at: BlockPos,
    ) {
        if mode != Mode::Survival {
            return;
        }
        let def = reg.def(block);
        let count = if def.is_some_and(|d| {
            d.state
                .is_some_and(|s| s.kind == mw_world::StateKind::Slab && s.index == 2)
        }) {
            2
        } else {
            1
        };
        if let Some(item) = bindings.drop_of(block) {
            self.drops.broken_in(
                loc.clone(),
                [at.x, at.y, at.z],
                item.0,
                count,
                items.max_stack(item),
            );
        }
        if let Some(def) = def {
            if let Some(bonus) =
                mw_sandbox::mapping::bonus_drop(items, &def.name, [at.x, at.y, at.z])
            {
                if let Some(id) = items.id(bonus) {
                    self.drops
                        .broken_in(loc, [at.x, at.y, at.z], id.0, 1, items.max_stack(id));
                }
            }
        }
    }

    /// 机器还出的物品（含带 `ItemData` 的堆叠）落在原位；流体洒在地上原样带回。
    pub(crate) fn drop_from_machines(
        &mut self,
        items: &ItemRegistry,
        dropped: Vec<Dropped>,
    ) -> Vec<Dropped> {
        crate::dropped::emit_dropped(&mut self.drops, items, dropped)
    }

    /// 玩家从眼睛位置朝视线方向丢出一堆物品（普通世界）。
    pub(crate) fn throw(&mut self, eye: DVec3, forward: Vec3, stack: ItemStack) {
        self.drops.throw(
            eye.to_array(),
            forward.to_array(),
            stack.item.0,
            stack.count,
        );
    }

    /// 玩家在指定空间/参考系内从出手点以含相对速度的初速丢出一堆物品。
    pub(crate) fn throw_in_with_vel(
        &mut self,
        loc: DropLocation,
        start: [f64; 3],
        vel: [f32; 3],
        stack: ItemStack,
    ) {
        self.drops
            .spawn_in(loc, start, vel, stack.item.0, stack.count, 1.6);
    }
}
