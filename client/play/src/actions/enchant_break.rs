//! 单机阶段 3 工具铭刻采掘接线：`area_work`（潜行降级 1×1）、`vein_chain`、
//! `auto_smelt`（含 `MoltenMagnet` 直收与掉落回退）、`silk_shape`、`fortune_ore`、
//! `unbreaking`、`dig_mend`、`curse_overheat`、`curse_greed` 与 `ArtisanBeat`。

use super::ACTIONS_ID;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::enchant::{
    greed_xp_bonus, is_silk_target, is_vein_target, mining_xp, ore_fortune_bonus, smelt_output,
    tool_wear_for_break,
};
use mw_items::enchant::{
    area_work_offsets, has_synergy, vein_chain_bfs, SynergyId, GREED_EXHAUST_COST,
};
use mw_items::enchant_stats::tool_enchant_state;
use mw_items::{ItemRegistry, ItemStack};
use mw_vitals::DamageSource;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

impl VoxelGame {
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
        let (tool_mod, _, _, _) = tool_enchant_state(items, stack, rt.tool.unstable_suspended);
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
            return vein_chain_bfs(
                [origin.x, origin.y, origin.z],
                tool_mod.vein_chain_limit,
                |p| world.block(BlockPos::new(p[0], p[1], p[2])) == Some(origin_block),
            )
            .into_iter()
            .skip(1)
            .map(|p| BlockPos::new(p[0], p[1], p[2]))
            .collect();
        }
        Vec::new()
    }

    /// 挖掘成功后结算工具铭刻：过热/散热、贪婪饱食与历练、修补、免耗/范围磨损、
    /// 自动熔炼（含 `MoltenMagnet` 直收与掉落回退）、精准塑形与矿脉析出额外产出。
    pub(crate) fn settle_enchant_break(
        &mut self,
        origin: BlockPos,
        block: BlockId,
        tool_before: Option<ItemStack>,
        survival: Option<&mut Survival<'_>>,
    ) {
        let (is_extra, extra_count) = self
            .dim
            .simulation
            .edit(ACTIONS_ID)
            .map(|st| {
                let extra = st.actions.ench.extra_targets.remove(&origin);
                let cnt = if extra {
                    0
                } else {
                    std::mem::take(&mut st.actions.ench.last_extra_count)
                };
                (extra, cnt)
            })
            .unwrap_or((false, 0));
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return;
        };
        let Some(stack) = tool_before else {
            return;
        };
        let (block_name, hardness_ms) = self
            .registry
            .def(block)
            .map_or_else(|| (String::new(), 0), |d| (d.name.clone(), d.break_ms));
        let now_ms = self.dim.simulation.now_ms();
        let in_water = self.player.body.in_liquid;
        let world_seed = self.seed() as u64;
        let (tool_mod, _, active, raw_data) = tool_enchant_state(
            s.items,
            stack,
            self.enchant_runtime().tool.unstable_suspended,
        );
        if !active {
            return;
        }
        if !is_extra {
            let mut burn_hit = false;
            let mut mend = false;
            let mut molten_free = false;
            let base_xp = mining_xp(hardness_ms, &block_name, false);
            let greed_bonus = greed_xp_bonus(base_xp, &tool_mod).saturating_sub(base_xp);
            if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
                let rt = &mut state.actions.ench.tool;
                if tool_mod.overheat_curse {
                    let (_, burned) = rt.record_overheat_mine(now_ms, in_water);
                    burn_hit = burned;
                }
                mend = rt.record_dig_mend(tool_mod.dig_mend_interval);
                if has_synergy(&tool_mod.synergies, SynergyId::MoltenMagnet) {
                    molten_free = rt.molten_magnet_skips_wear();
                }
                if greed_bonus > 0 {
                    state.actions.progress.award_xp(greed_bonus);
                }
            }
            if tool_mod.greed_xp_bonus_permille > 0 {
                self.life.pending_activity.blocks_broken = self
                    .life
                    .pending_activity
                    .blocks_broken
                    .saturating_add(GREED_EXHAUST_COST);
            }
            let cur_wear = s.items.tool_wear(stack);
            let want_wear = tool_wear_for_break(
                &tool_mod,
                raw_data.as_ref(),
                1 + extra_count,
                world_seed,
                cur_wear,
                molten_free,
            );
            if let Some(held) = s.inv.held() {
                if held.item == stack.item {
                    let mut adjusted = if want_wear < 1 {
                        s.items.repair_tool(held, 1 - want_wear)
                    } else if want_wear > 1 {
                        s.items.damage_tool(held, want_wear - 1).unwrap_or(held)
                    } else {
                        held
                    };
                    if mend {
                        adjusted = s.items.repair_tool(adjusted, 1);
                    }
                    s.inv.inv.set(s.inv.selected, Some(adjusted));
                }
            }
            if burn_hit {
                let _ = self.apply_damage(DamageSource::Fire, 1);
            }
        }
        let pos_arr = [origin.x, origin.y, origin.z];
        let drop_id = self.bindings.drop_of(block);
        if tool_mod.silk_shape && is_silk_target(&block_name) {
            if let Some(id) = self.bindings.item_of(block) {
                if let Some(st) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                    st.base
                        .loose
                        .drops_mut()
                        .broken(pos_arr, id.0, 1, s.items.max_stack(id));
                }
            }
        } else if tool_mod.auto_smelt {
            let recipes = self.dim.simulation.state().base.recipes.clone();
            let key = drop_id
                .map(|id| s.items.get(id).key.as_str())
                .unwrap_or(block_name.as_str());
            if let Some(out_key) = smelt_output(&recipes, s.items, key) {
                if let Some(id) = s.items.id(&out_key) {
                    let direct = has_synergy(&tool_mod.synergies, SynergyId::MoltenMagnet);
                    let rest = if direct {
                        s.inv.give(s.items, ItemStack::new(id, 1))
                    } else {
                        Some(ItemStack::new(id, 1))
                    };
                    if let Some(rem) = rest {
                        if let Some(st) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                            st.base.loose.drops_mut().broken(
                                pos_arr,
                                rem.item.0,
                                rem.count,
                                s.items.max_stack(rem.item),
                            );
                        }
                    }
                }
            }
        } else {
            let bonus = ore_fortune_bonus(world_seed, pos_arr, &block_name, raw_data.as_ref());
            if bonus > 0 {
                if let Some(id) = drop_id {
                    if let Some(st) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                        st.base.loose.drops_mut().broken(
                            pos_arr,
                            id.0,
                            bonus,
                            s.items.max_stack(id),
                        );
                    }
                }
            }
        }
    }
}
