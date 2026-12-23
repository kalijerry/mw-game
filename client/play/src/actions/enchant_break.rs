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

    /// 挖掘成功后结算工具铭刻：过热/散热、贪婪饱食与防刷历练、修补、免耗/范围磨损与损坏、
    /// 自动熔炼（含 `MoltenMagnet` 直收与掉落回退）、精准塑形与矿脉析出。
    ///
    /// 返回 `true` 表示工具损坏提示已由本函数处理（或工具被免耗/修补保住），调用方无需重复提示。
    pub(crate) fn settle_enchant_break(
        &mut self,
        origin: BlockPos,
        block: BlockId,
        tool_before: Option<ItemStack>,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> bool {
        let (is_extra, extra_count, is_replace, base_xp) = self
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
                let replace = st.actions.ench.replace_drops.remove(&origin);
                let xp = st.actions.ench.last_natural_xp.remove(&origin).unwrap_or(0);
                (extra, cnt, replace, xp)
            })
            .unwrap_or((false, 0, false, 0));
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return false;
        };
        let Some(stack) = tool_before else {
            return false;
        };
        let block_name = self
            .registry
            .def(block)
            .map_or_else(String::new, |d| d.name.clone());
        let now_ms = self.dim.simulation.now_ms();
        let in_water = self.player.body.in_liquid;
        let world_seed = self.seed() as u64;
        let (tool_mod, _, active, raw_data) = tool_enchant_state(
            s.items,
            stack,
            self.enchant_runtime().tool.unstable_suspended,
        );
        if !active {
            return false;
        }
        let mut handled_broken_notice = false;
        if !is_extra {
            let mut burn_hit = false;
            let mut mend = false;
            let mut molten_free = false;
            // 仅对 `settle_xp` 判定为天然方块且产生了基础历练的挖掘发放 `curse_greed` 加成，防原地放挖刷点。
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
            let target_wear = cur_wear.saturating_add(want_wear);
            let saved_wear = if mend {
                target_wear.saturating_sub(1)
            } else {
                target_wear
            };
            let max_dur = s
                .items
                .get(stack.item)
                .tool
                .map(|t| t.max_durability)
                .unwrap_or(u32::MAX);
            match s.inv.held() {
                Some(held) if held.item == stack.item => {
                    if saved_wear >= max_dur {
                        s.inv.inv.set(s.inv.selected, None);
                        let name = crate::i18n::item_def_name(s.items.get(held.item));
                        notices.push(crate::i18n::tr_args("play.tool.broken", &[("name", &name)]));
                        handled_broken_notice = true;
                    } else {
                        let adjusted = s.items.with_entry(
                            held,
                            mw_items::TOOL_WEAR_KEY,
                            (saved_wear > 0).then(|| saved_wear.to_le_bytes().to_vec()),
                        );
                        s.inv.inv.set(s.inv.selected, Some(adjusted));
                    }
                }
                None if s.items.get(stack.item).tool.is_some() && saved_wear < max_dur => {
                    // `mw-actions` 已扣到最后一点损毁，但免耗/修补保住了本次耐久：恢复工具并抑制损坏提示。
                    let restored = s.items.with_entry(
                        stack,
                        mw_items::TOOL_WEAR_KEY,
                        (saved_wear > 0).then(|| saved_wear.to_le_bytes().to_vec()),
                    );
                    s.inv.inv.set(s.inv.selected, Some(restored));
                    handled_broken_notice = true;
                }
                _ => {}
            }
            if burn_hit {
                let _ = self.apply_damage(DamageSource::Fire, 1);
            }
        }
        let pos_arr = [origin.x, origin.y, origin.z];
        let drop_id = self.bindings.drop_of(block);
        if is_replace && tool_mod.silk_shape && is_silk_target(&block_name) {
            if let Some(id) = self.bindings.item_of(block) {
                if let Some(st) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                    st.base
                        .loose
                        .drops_mut()
                        .broken(pos_arr, id.0, 1, s.items.max_stack(id));
                }
            }
        } else if is_replace && tool_mod.auto_smelt {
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
        } else if !is_replace
            && mw_world::can_harvest(
                self.registry.harvest(block),
                super::enchant_break_plan::mining_tool_of(s.items, stack),
            )
        {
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
        handled_broken_notice
    }
}
