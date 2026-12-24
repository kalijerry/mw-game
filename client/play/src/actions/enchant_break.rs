//! 单机阶段 3 工具铭刻采掘接线：`area_work`（潜行降级 1×1）、`vein_chain`、
//! `auto_smelt`（含 `MoltenMagnet` 直收与掉落回退）、`silk_shape`、`fortune_ore`、
//! `unbreaking`、`dig_mend`、`curse_overheat`、`curse_greed` 与 `ArtisanBeat`。

use super::ACTIONS_ID;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::enchant::{
    greed_xp_bonus, is_silk_target, is_vein_target, ore_fortune_bonus, smelt_output,
    tool_wear_for_break,
};
use mw_items::enchant::{
    area_work_offsets, has_synergy, vein_chain_bfs, SynergyId, GREED_EXHAUST_COST,
};
use mw_items::enchant_stats::tool_enchant_state;
use mw_items::{ItemRegistry, ItemStack};
use mw_vitals::DamageSource;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Coord};
mod settle_enchant_break;

impl VoxelGame {
    /// 判定本次挖掘是否由 `silk_shape` 或 `auto_smelt` 接管替代基础掉落。
    ///
    /// 命中时调用方需向 `Action::Break` 传 `BREAK_NO_DROP`，避免与基础掉落重复产出。
    pub(crate) fn enchant_replaces_drop(
        &self,
        block: BlockId,
        held: Option<ItemStack>,
        items: &ItemRegistry,
        harvest_ok: bool,
    ) -> bool {
        if !harvest_ok {
            return false;
        }
        let Some(stack) = held else {
            return false;
        };
        let rt = self.enchant_runtime();
        let (tool_mod, _, active, _) = tool_enchant_state(items, stack, rt.tool.unstable_suspended);
        if !active {
            return false;
        }
        let block_name = self
            .registry
            .def(block)
            .map(|d| d.name.as_str())
            .unwrap_or("");
        if tool_mod.silk_shape && is_silk_target(block_name) {
            return self.bindings.item_of(block).is_some();
        }
        if tool_mod.auto_smelt {
            let recipes = self.dim.simulation.state().base.recipes.clone();
            let drop_id = self.bindings.drop_of(block);
            let key = drop_id
                .map(|id| items.get(id).key.as_str())
                .unwrap_or(block_name);
            return smelt_output(&recipes, items, key)
                .and_then(|k| items.id(&k))
                .is_some();
        }
        false
    }

    /// 计算 `area_work`（潜行降级 1×1）与 `vein_chain`（六邻域 BFS）额外目标格。
    pub(crate) fn enchant_extra_targets(
        &self,
        origin: BlockPos,
        origin_block: BlockId,
        face: u8,
        sneaking: bool,
        held: Option<ItemStack>,
        items: &ItemRegistry,
    ) -> Vec<BlockPos> {
        let Some(stack) = held else {
            return Vec::new();
        };
        let rt = self.enchant_runtime();
        let (tool_mod, _, active, _) = tool_enchant_state(items, stack, rt.tool.unstable_suspended);
        if !active {
            return Vec::new();
        }
        if tool_mod.area_work_level > 0 {
            return area_work_offsets(tool_mod.area_work_level, face, sneaking)
                .into_iter()
                .filter(|d| *d != [0, 0, 0])
                .map(|d| origin.offset(d))
                .collect();
        }
        if tool_mod.vein_chain_limit > 0 {
            let name = self
                .registry
                .def(origin_block)
                .map(|d| d.name.as_str())
                .unwrap_or("");
            if !is_vein_target(name) {
                return Vec::new();
            }
            let world = self.dim.streamer.world();
            let to_bp = |p: [i64; 3]| BlockPos::new(p[0] as Coord, p[1] as Coord, p[2] as Coord);
            let start = [origin.x, origin.y, origin.z].map(i64::from);
            return vein_chain_bfs(start, tool_mod.vein_chain_limit, |p| {
                world.block(to_bp(p)) == Some(origin_block)
            })
            .into_iter()
            .skip(1)
            .map(to_bp)
            .collect();
        }
        Vec::new()
    }
}
