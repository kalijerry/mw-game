//! 单机阶段 3 铭刻附魔运行期接线：护甲与移动效果、过热散热、踏水/踏熔临时块超时还原。
//!
//! 全部状态为纯整数运行期结构，不写入 `ItemData`；
//! 踏水凝冰与踏熔行石超时还原时只写回仍等于临时方块的格，绝不覆写玩家放置物。

use super::ACTIONS_ID;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_items::enchant::{
    effective_mine_speed_permille, stride_offsets, thorn_shock_pulse_damage, ArmorRuntimeState,
    TempBlockTracker, ToolEnchantMod, ToolRuntimeState, TEMP_BLOCK_TTL_MS,
    WIND_GLIDE_FALL_CAP_MM_S,
};
use mw_items::enchant_stats::{durability_permille, tool_enchant_state, CombinedArmorEnchant};
use mw_vitals::DamageSource;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Coord, FluidClass};

/// 挂在 `ActionHost` 上的轻量铭刻运行期状态。
#[derive(Clone, Debug, Default)]
pub(crate) struct EnchantRuntime {
    pub tool: ToolRuntimeState,
    pub armor: ArmorRuntimeState,
    pub temp_blocks: TempBlockTracker,
    /// 当前帧由 `area_work`/`vein_chain` 追加的额外破坏格（主格按本轮总数计一次磨损/过热）。
    pub extra_targets: std::collections::BTreeSet<BlockPos>,
    pub last_extra_count: usize,
    /// 当前批次由 `silk_shape`/`auto_smelt` 替代基础掉落的坐标集合。
    pub replace_drops: std::collections::BTreeSet<BlockPos>,
    /// 本批次 `settle_xp` 实际发放的天然方块基础历练（防刷，防止 `curse_greed` 绕过）。
    pub last_natural_xp: std::collections::BTreeMap<BlockPos, u64>,
}

impl EnchantRuntime {
    /// 清理本批次未消费的临时挖掘状态，避免主格被拒后串扰下一次挖掘。
    pub fn clear_pending_break(&mut self) {
        self.extra_targets.clear();
        self.last_extra_count = 0;
        self.replace_drops.clear();
        self.last_natural_xp.clear();
    }
}

impl VoxelGame {
    pub(crate) fn enchant_runtime(&self) -> EnchantRuntime {
        self.dim.simulation.state().actions.ench.clone()
    }
    pub(crate) fn on_enchant_blocks_changed(&mut self, changed: &[BlockPos]) {
        let world = self.dim.streamer.world();
        let pairs: Vec<_> = changed
            .iter()
            .filter_map(|&p| world.block(p).map(|id| ([p.x, p.y, p.z], id.0)))
            .collect();
        if let Some(state) = (!pairs.is_empty())
            .then(|| self.dim.simulation.edit(ACTIONS_ID))
            .flatten()
        {
            for (pos, id) in pairs {
                state.actions.ench.temp_blocks.on_block_changed(pos, id);
            }
        }
    }

    /// 刷新工具与护甲的附魔效果到 `player.cfg`、`life` 与 `loose.magnet_radius`。
    ///
    /// 每帧在 `wear_effects` 中调用一次；使用保存的基础跳跃/沉降速度，绝不逐帧累乘。
    pub(crate) fn refresh_enchant_effects(&mut self, survival: Option<&Survival<'_>>) {
        let now_ms = self.dim.simulation.now_ms();
        let in_water = self.player.body.in_liquid;
        let head_in_water = self.player.body.head_in_liquid;
        let old_grav = self.player.cfg.old_gravity();
        let (base_jump, base_sink) = match self.life.base_motion {
            Some((g, j, s)) if g == old_grav => (j, s),
            _ => {
                let pair = (
                    old_grav,
                    self.player.cfg.jump_speed,
                    self.player.cfg.sink_speed,
                );
                self.life.base_motion = Some(pair);
                (pair.1, pair.2)
            }
        };
        let Some(s) = survival else {
            self.life.armor_ench = CombinedArmorEnchant::default();
            self.player.cfg.jump_speed = base_jump;
            self.player.cfg.sink_speed = base_sink;
            return;
        };
        let (tool_mod, armor_ench, overheated, armor_suspended) = if let Some(state) =
            self.dim.simulation.edit(ACTIONS_ID)
        {
            let rt = &mut state.actions.ench;
            rt.tool.cool_overheat(now_ms, in_water);
            let (tm, has_un, _, _) = s.inv.held().map_or_else(
                || (ToolEnchantMod::default(), false, false, None),
                |h| tool_enchant_state(s.items, h, rt.tool.unstable_suspended),
            );
            let active_tool = s.inv.held().is_some_and(|h| {
                rt.tool
                    .update_unstable(durability_permille(s.items, h), has_un)
            });
            let tm = if active_tool {
                tm
            } else {
                ToolEnchantMod::default()
            };
            let ench = s
                .inv
                .armor_enchant_summary(s.items, rt.armor.unstable_suspended);
            for slot in 0..4 {
                rt.armor.unstable_suspended[slot] = ench.has_unstable[slot] && !ench.active[slot];
            }
            let mag = s.inv.max_magnet_radius(
                s.items,
                rt.tool.unstable_suspended,
                rt.armor.unstable_suspended,
            );
            state.base.loose.magnet_radius = f32::from(mag);
            (
                tm,
                ench,
                rt.tool.is_overheated(now_ms),
                rt.armor.unstable_suspended,
            )
        } else {
            (
                ToolEnchantMod::default(),
                CombinedArmorEnchant::default(),
                false,
                [false; 4],
            )
        };
        let mine_mult = effective_mine_speed_permille(
            tool_mod.speed_bonus_permille,
            overheated,
            head_in_water,
            armor_ench.aqua_breath_level,
        );
        self.player.cfg.mine_scale *= mine_mult as f32 / 1_000.0;
        if armor_ench.move_speed_permille != 0 {
            self.player.cfg.gear_scale *=
                (1_000 + armor_ench.move_speed_permille).max(100) as f32 / 1_000.0;
        }
        self.player.cfg.jump_speed =
            base_jump * (1_000 + armor_ench.jump_permille).max(200) as f32 / 1_000.0;
        self.player.cfg.sink_speed = if armor_ench.heavy_active {
            base_sink * 1.5
        } else {
            base_sink
        };
        if armor_ench.wind_glide
            && self.player.body.sprinting
            && !self.player.body.on_ground
            && !self.player.body.in_liquid
        {
            let cap = -(WIND_GLIDE_FALL_CAP_MM_S as f32 / 1_000.0);
            if self.player.body.vel.y < cap {
                self.player.body.vel.y = cap;
            }
        }
        if armor_ench.breath_bonus_permille > 0 {
            let bonus = (u64::from(self.life.max_air_ms)
                * u64::from(armor_ench.breath_bonus_permille))
                / 1_000;
            self.life.max_air_ms = self.life.max_air_ms.saturating_add(bonus as u32);
        }
        self.life.armor = s.inv.armor_stats_enchanted(s.items, armor_suspended);
        self.life.armor_ench = armor_ench;
    }

    /// 每帧推进 `frost_stride` / `magma_walk` 临时凝结与超时还原（不覆写玩家放置物）。
    pub(crate) fn step_enchant_world(&mut self, survival: Option<&Survival<'_>>, sneaking: bool) {
        let now_ms = self.dim.simulation.now_ms();
        let expired = self
            .dim
            .simulation
            .edit(ACTIONS_ID)
            .map(|s| s.actions.ench.temp_blocks.drain_expired(now_ms))
            .unwrap_or_default();
        let restore_sets: Vec<_> = expired
            .into_iter()
            .filter_map(|e| {
                let pos = BlockPos::new(e.pos[0], e.pos[1], e.pos[2]);
                (self.dim.streamer.world().block(pos) == Some(BlockId(e.placed)))
                    .then_some((pos, BlockId(e.original)))
            })
            .collect();
        if !restore_sets.is_empty() {
            if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
                super::commit_terrain_checked(
                    self.dim.streamer.world_mut(),
                    &self.registry,
                    &mut state.actions.terrain,
                    &restore_sets,
                    now_ms,
                );
            }
        }
        if !survival.is_some_and(|s| s.mode == Mode::Survival)
            || sneaking
            || self.player.body.flying
        {
            return;
        }
        let (frost_r, magma_r) = (
            self.life.armor_ench.frost_radius,
            self.life.armor_ench.magma_radius,
        );
        if frost_r == 0 && magma_r == 0 {
            return;
        }
        let ice = self.registry.lookup("base:ice");
        let stone = self
            .registry
            .lookup("base:basalt")
            .or_else(|| self.registry.lookup("base:stone"));
        let feet = [
            self.player.body.pos.x.floor() as Coord,
            self.player.body.pos.y.floor() as Coord,
            self.player.body.pos.z.floor() as Coord,
        ];
        let mut to_place = Vec::new();
        for (r, target_class, replace) in [
            (frost_r, FluidClass::Water, ice),
            (magma_r, FluidClass::Lava, stone),
        ] {
            let Some(new_id) = replace else { continue };
            for d in stride_offsets(r) {
                let p = [feet[0] + d[0], feet[1] + d[1], feet[2] + d[2]];
                let bp = BlockPos::new(p[0], p[1], p[2]);
                let Some(orig) = self.dim.streamer.world().block(bp) else {
                    continue;
                };
                if self.registry.fluid_class(orig) != Some(target_class) {
                    continue;
                }
                to_place.push((bp, new_id, orig));
            }
        }
        if !to_place.is_empty() {
            let sets: Vec<_> = to_place
                .iter()
                .map(|&(bp, new_id, _)| (bp, new_id))
                .collect();
            if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
                let (_, changed) = super::commit_terrain_checked(
                    self.dim.streamer.world_mut(),
                    &self.registry,
                    &mut state.actions.terrain,
                    &sets,
                    now_ms,
                );
                for (bp, new_id, orig) in to_place {
                    if changed.contains(&bp) {
                        state.actions.ench.temp_blocks.place(
                            [bp.x, bp.y, bp.z],
                            orig.0,
                            new_id.0,
                            now_ms,
                            TEMP_BLOCK_TTL_MS,
                        );
                    }
                }
            }
        }
    }

    /// 结算一次受击时的护甲铭刻效果（`shock_ward`、`ThornShock`、`thorn_shell`）。
    pub(crate) fn on_armor_enchant_hit(&mut self, source: DamageSource, raw_amount: u32) {
        if raw_amount == 0 || source.bypasses_armor() {
            return;
        }
        let now_ms = self.dim.simulation.now_ms();
        let shock_cd = self.life.armor_ench.shock_cooldown_ms;
        let thorn_dmg = self.life.armor_ench.thorn_damage;
        let thorn_shock = self.life.armor_ench.thorn_shock;
        let (shock_fired, thorn_fired) = self
            .dim
            .simulation
            .edit(ACTIONS_ID)
            .map(|s| {
                let rt = &mut s.actions.ench.armor;
                let sf = rt.try_trigger_shock(now_ms, shock_cd);
                let tf = matches!(source, DamageSource::Mob(_))
                    && thorn_dmg > 0
                    && rt.try_trigger_thorn(now_ms);
                (sf, tf)
            })
            .unwrap_or((false, false));
        if thorn_fired {
            self.life.pending_armor_wear.push(1);
        }
        if shock_fired && thorn_shock {
            let _pulse = thorn_shock_pulse_damage(raw_amount);
            #[cfg(feature = "combat")]
            let _ = mw_combat::blast_impulse([1, 0, 0], 6, 0);
        }
    }
}
