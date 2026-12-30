//! 体征推进用的周围情况：按玩家的权威位置读地形，判断熔岩、水、头卡方块与虚空。
//!
//! 判法与单机一致：身体取脚上 0.4 格，头取当前姿态的眼高；流体种类从方块注册表的 `fluid_class` 读取；
//! 头所在格实心且不透明算卡进方块；脚低于当前维度虚空阈值算掉进虚空（主世界取存档配置，其余维度固定为 `DEFAULT_VOID_Y`）。
//! 没有位姿、创造模式或不在当前维度时不判伤害（圣所的虚空除外）；自然回复由饮食域覆盖。

use super::act_terrain::LocalTerrain;
use super::block_table::reference;
use super::state::AuthorityState;
use crate::save_read::DEFAULT_VOID_Y;
use mw_coord::Coord;
use mw_mod_diet::Ward;
use mw_mod_player::Mode;
use mw_mod_terrain::TerrainRead;
use mw_mod_vitals::{ColdSensitivity, StatusEffects, StatusKind, Surroundings};
use mw_player::Posture;
use mw_session::PlayerId;
use mw_world::BlockRegistry;

mod hazard;
pub(super) use hazard::{adjusted_fall_damage, adjusted_fire_damage, should_drown};

impl AuthorityState {
    /// `player` 所在维度的虚空阈值：主世界取存档配置，其余维度（含圣所）固定为 [`DEFAULT_VOID_Y`]。
    pub(super) fn void_y_for(&self, player: PlayerId) -> f32 {
        if self.route.cur_dim.is_main() && self.route.dims.current(player).dim.is_main() {
            self.server.void_y
        } else {
            DEFAULT_VOID_Y
        }
    }
    /// `player` 此刻的周围情况。
    pub(super) fn surroundings(&self, player: PlayerId) -> Surroundings {
        let calm = Surroundings {
            regen: true,
            ..Surroundings::default()
        };
        let base_air = self.life.vitals.state.config().max_air_ms;
        let max_air_ms = self.players.state.core(player.0).map_or(base_air, |c| {
            let reg = self.players.registry();
            let air = c.active().loadout(reg).breath_ms(base_air);
            let ench = c
                .active()
                .armor_enchant_summary(reg, self.suspended_armor(player));
            let bonus = (u64::from(air) * u64::from(ench.breath_bonus_permille)) / 1_000;
            air.saturating_add(bonus as u32)
        });
        let creative = self
            .players
            .state
            .core(player.0)
            .is_none_or(|c| c.mode == Mode::Creative);
        let here = self.route.cur_dim.is_main() && self.route.dims.current(player).dim.is_main();
        let mut env = match (self.player_feet(player), creative, here) {
            (Some(feet), false, true) => {
                let eye = self.player_pose(player).map_or_else(
                    || f64::from(Posture::Standing.eye_height()),
                    |pose| super::presence::motion::eye_height(&pose),
                );
                self.surroundings_eyed(feet, eye).unwrap_or(calm)
            }
            (Some(feet), false, false) => Surroundings {
                below_void: self.fell_from_sanctum(player, feet),
                ..calm
            },
            _ => calm,
        };
        env.max_air_ms = max_air_ms;
        env.freeze_immune = hazard::has_light_leather_armor(self, player);
        let base_fire_resist = self.players.state.core(player.0).map_or(0, |c| {
            c.active().loadout(self.players.registry()).fire_resist()
        });
        env.fire_resist = self.status_effects(player).map_or(base_fire_resist, |fx| {
            if adjusted_fire_damage(1, fx) == 0 {
                100
            } else {
                base_fire_resist
            }
        });
        if env.head_in_water
            && self
                .status_effects(player)
                .is_some_and(|fx| !should_drown(0, fx))
        {
            env.head_in_water = false;
        }
        if self.warded(player, Ward::Heat) {
            env.fire_resist = 100;
        }
        if self.warded(player, Ward::Breath) {
            env.head_in_water = false;
        }
        env.regen_percent = self.diet_buffs(player).regen_percent();
        super::srv_cmd::gamerule::apply_env_rules(self, &mut env);
        env
    }

    fn fell_from_sanctum(&self, player: PlayerId, feet: [f64; 3]) -> bool {
        self.route.dims.current(player).dim.as_str() == mw_mainline::VOID_SANCTUM_DIM
            && feet[1] < f64::from(DEFAULT_VOID_Y)
    }

    /// 按站姿看 `feet` 处的玩家周围的情况。地形或方块参考表不可用时没有结论。
    #[cfg(test)]
    pub(super) fn surroundings_at(&self, feet: [f64; 3]) -> Option<Surroundings> {
        self.surroundings_eyed(feet, f64::from(Posture::Standing.eye_height()))
    }

    /// 脚底在 `feet`、眼睛在脚上 `eye` 格的玩家周围的情况。
    fn surroundings_eyed(&self, feet: [f64; 3], eye: f64) -> Option<Surroundings> {
        let (snap, reg) = (self.terrain_snapshot().ok()?, reference().ok()?);
        let cell = feet.map(|c| c.floor() as Coord);
        let lo = cell.map(|c| c - 2);
        let hi = cell.map(|c| c + 3);
        let terrain =
            LocalTerrain::gather(snap, &self.catalog.block_table, &self.chunk_revs, lo, hi);
        let kind = |dy: f64| {
            let at = [feet[0], feet[1] + dy, feet[2]].map(|c| c.floor() as Coord);
            let name = terrain
                .block(at)
                .and_then(|b| self.catalog.block_names.get(b.0 as usize))
                .map(String::as_str);
            let id = name.and_then(|n| reg.lookup(n));
            let class = id.and_then(|id| reg.fluid_class(id));
            let def = id.and_then(|id| reg.def(id));
            (
                class == Some(mw_world::FluidClass::Lava),
                class == Some(mw_world::FluidClass::Water),
                def.is_some_and(|d| d.solid && d.opaque),
                hazard::is_powder_snow_name(name),
            )
        };
        let (lava, water, _, body_snow) = kind(f64::from(0.4_f32));
        let (_, head_water, head_solid, head_snow) = kind(eye);
        let void_y = if self.route.cur_dim.is_main() {
            self.server.void_y
        } else {
            DEFAULT_VOID_Y
        };
        Some(Surroundings {
            in_lava: lava,
            in_water: water,
            head_in_water: head_water,
            head_in_solid: head_solid,
            below_void: feet[1] < f64::from(void_y),
            regen: true,
            fast_regen: false,
            regen_percent: 0,
            starving: false,
            max_air_ms: 0,
            fire_resist: 0,
            in_powder_snow: body_snow || head_snow,
            freeze_immune: false,
            cold_sensitivity: ColdSensitivity::Normal,
        })
    }
}

/// 重放日志里的一次环境改动：太阳偏移（补码）就是它的修订。
pub(super) fn redo_environment(
    st: &mut super::state::AuthorityState,
    stage: &[u8],
    post_rev: u64,
) -> anyhow::Result<()> {
    use mw_runtime::action::Stage;
    let stage = mw_mod_environment::EnvironmentStage::decode(stage)
        .map_err(|e| anyhow::anyhow!("environment stage: {e}"))?;
    mw_mod_environment::commit(st.wildlife.environment_state_mut(), &stage);
    st.wildlife.refresh_environment();
    if st.wildlife.environment_state_mut().env().solar_offset_ms() as u64 != post_rev {
        anyhow::bail!("domain environment redone to another offset");
    }
    Ok(())
}

impl AuthorityState {
    /// 对玩家提交一条体征域状态效果操作（写入日志与分片，断线重连后不丢失）。
    fn run_vitals_effect_op(
        &mut self,
        player: PlayerId,
        op: mw_mod_vitals::Op,
        now: u64,
    ) -> anyhow::Result<mw_mod_vitals::Outcome> {
        use mw_runtime::action::Stage;
        use mw_runtime::Domain;
        let intent = mw_mod_vitals::Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = mw_mod_vitals::VitalsDomain::check(&self.life.vitals.state, &intent)
            .map_err(|r| anyhow::anyhow!("status effect rejected: {r:?}"))?;
        let mut stage = mw_mod_vitals::VitalsStage::default();
        mw_mod_vitals::VitalsDomain::apply(&self.life.vitals.state, &mut stage, &checked.plan)
            .map_err(|r| anyhow::anyhow!("status effect rejected: {r:?}"))?;
        if !stage.is_empty() {
            let part = self.life.vitals.part(player.0, &stage, None);
            let who = (player, mw_session::OpId(0), now, mw_session::Digest(0));
            self.log_parts(
                super::handoff::Ledger::Server,
                who,
                mw_journal::Handoff::None,
                vec![part],
                &[],
            )?;
            self.life.vitals.commit(player.0, stage, None, now);
        }
        Ok(checked.plan.outcome)
    }

    /// 为玩家施加或刷新定时状态效果（或立即结算瞬间效果）。
    pub(super) fn apply_status_effect(
        &mut self,
        player: PlayerId,
        kind: StatusKind,
        amplifier: u8,
        duration_ms: u64,
    ) -> bool {
        let now = self.world.now_ms();
        let before = self
            .life
            .vitals
            .rec(player.0)
            .map(|r| (r.health(), r.effects().clone()));
        let ok = self
            .run_vitals_effect_op(
                player,
                mw_mod_vitals::Op::ApplyEffect {
                    kind,
                    amplifier,
                    duration_ms,
                },
                now,
            )
            .is_ok();
        if !ok {
            return false;
        }
        let after = self
            .life
            .vitals
            .rec(player.0)
            .map(|r| (r.health(), r.effects().clone()));
        before != after
    }

    /// 清空玩家全部状态效果（例如饮用牛奶桶）。
    pub(super) fn clear_status_effects(&mut self, player: PlayerId) -> anyhow::Result<()> {
        let now = self.world.now_ms();
        self.run_vitals_effect_op(player, mw_mod_vitals::Op::ClearEffects, now)?;
        Ok(())
    }

    /// 只读查询玩家当前生效中的定时状态效果容器；空时返回 `None`。
    pub(super) fn status_effects(&self, player: PlayerId) -> Option<&StatusEffects> {
        self.life
            .vitals
            .rec(player.0)
            .map(mw_mod_vitals::VitalsRec::effects)
            .filter(|fx| !fx.is_empty())
    }

    /// 按游戏时间推进玩家定时状态效果并结算再生/中毒/凋蚀/霜冻生命变化。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn tick_status_effects(
        &mut self,
        player: PlayerId,
        elapsed_ms: u64,
        now: u64,
    ) -> anyhow::Result<()> {
        if self.status_effects(player).is_none() {
            return Ok(());
        }
        self.run_vitals_effect_op(player, mw_mod_vitals::Op::TickEffects { elapsed_ms }, now)?;
        Ok(())
    }
}

#[cfg(test)]
mod hazard_tests;
#[cfg(test)]
mod tests;
