//! 体征推进用的周围情况：按玩家的权威位置读地形，判断熔岩、水、头卡方块与虚空。
//!
//! 判法与单机一致：身体取脚上 0.4 格，头取当前姿态的眼高；流体种类从方块注册表的 `fluid_class` 读取；
//! 头所在格实心且不透明算卡进方块；脚低于 `VOID_Y` 算掉进虚空。
//! 没有位姿、创造模式或不在当前维度时不判伤害（圣所的虚空除外）；自然回复由饮食域覆盖。

use super::act_terrain::LocalTerrain;
use super::block_table::reference;
use super::state::AuthorityState;
use mw_coord::Coord;
use mw_mod_diet::Ward;
use mw_mod_player::Mode;
use mw_mod_terrain::TerrainRead;
use mw_mod_vitals::{StatusEffects, StatusKind, Surroundings};
use mw_player::Posture;
use mw_session::PlayerId;
use mw_world::BlockRegistry;

/// 脚低于此高度算掉进虚空，与单机相同。
pub(super) const VOID_Y: f32 = -32.0;

impl AuthorityState {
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
        env
    }

    fn fell_from_sanctum(&self, player: PlayerId, feet: [f64; 3]) -> bool {
        self.route.dims.current(player).dim.as_str() == mw_mainline::VOID_SANCTUM_DIM
            && feet[1] < f64::from(VOID_Y)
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
            let id = terrain
                .block(at)
                .and_then(|b| self.catalog.block_names.get(b.0 as usize))
                .and_then(|name| reg.lookup(name));
            let class = id.and_then(|id| reg.fluid_class(id));
            let def = id.and_then(|id| reg.def(id));
            (
                class == Some(mw_world::FluidClass::Lava),
                class == Some(mw_world::FluidClass::Water),
                def.is_some_and(|d| d.solid && d.opaque),
            )
        };
        let (lava, water, _) = kind(f64::from(0.4_f32));
        let (_, head_water, head_solid) = kind(eye);
        Some(Surroundings {
            in_lava: lava,
            in_water: water,
            head_in_water: head_water,
            head_in_solid: head_solid,
            below_void: feet[1] < f64::from(VOID_Y),
            regen: true,
            fast_regen: false,
            regen_percent: 0,
            starving: false,
            max_air_ms: 0,
            fire_resist: 0,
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
    /// 为玩家施加或刷新定时状态效果。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn apply_status_effect(
        &mut self,
        player: PlayerId,
        kind: StatusKind,
        amplifier: u8,
        duration_ms: u64,
    ) -> bool {
        self.life
            .vitals
            .effects
            .entry(player.0)
            .or_default()
            .apply(kind, amplifier, duration_ms)
    }

    /// 只读查询玩家当前生效中的定时状态效果容器。
    pub(super) fn status_effects(&self, player: PlayerId) -> Option<&StatusEffects> {
        self.life.vitals.effects.get(&player.0)
    }

    /// 可变获取玩家定时状态效果容器（不存在时自动创建）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn status_effects_mut(&mut self, player: PlayerId) -> &mut StatusEffects {
        self.life.vitals.effects.entry(player.0).or_default()
    }

    /// 按游戏时间推进玩家定时状态效果并结算再生/中毒生命变化。
    pub(super) fn tick_status_effects(
        &mut self,
        player: PlayerId,
        elapsed_ms: u64,
        now: u64,
    ) -> anyhow::Result<()> {
        use mw_runtime::action::Stage;
        use mw_runtime::Domain;
        let Some(rec) = self.life.vitals.rec(player.0).copied() else {
            return Ok(());
        };
        let max_hp = self.life.vitals.state.config().max_health;
        let delta = {
            let Some(fx) = self.life.vitals.effects.get_mut(&player.0) else {
                return Ok(());
            };
            let (_, delta) = apply_effect_tick_hp(rec.health(), max_hp, elapsed_ms, fx);
            if fx.is_empty() {
                self.life.vitals.effects.remove(&player.0);
            }
            delta
        };
        if delta == 0 {
            return Ok(());
        }
        let op = if delta > 0 {
            mw_mod_vitals::Op::Heal {
                amount: delta as u32,
            }
        } else {
            if self.creative(player) {
                return Ok(());
            }
            mw_mod_vitals::Op::Damage {
                amount: (-delta) as u32,
                cause: mw_mod_vitals::DamageSource::Command,
            }
        };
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
        Ok(())
    }
}

/// 按定时状态效果修正火焰与岩浆伤害：防火生效时免疫（返回 `0`），否则原样返回。
pub(super) fn adjusted_fire_damage(raw_dmg: u32, effects: &StatusEffects) -> u32 {
    if effects.fire_damage_multiplier() == 0.0 {
        0
    } else {
        raw_dmg
    }
}

/// 按定时状态效果修正跌落伤害：缓降生效时免摔伤（返回 `0`），否则原样返回。
pub(super) fn adjusted_fall_damage(raw_dmg: u32, effects: &StatusEffects) -> u32 {
    if effects.fall_damage_negated() {
        0
    } else {
        raw_dmg
    }
}

/// 判断氧气耗尽后是否应当溺水：水下呼吸生效时免溺水，否则仅在 `air == 0` 时溺水。
pub(super) fn should_drown(air: u32, effects: &StatusEffects) -> bool {
    air == 0 && !effects.has(StatusKind::WaterBreathing)
}

/// 推进定时状态效果容器并返回 `(new_hp, delta)`：
/// - 再生回复封顶到 `max_hp`（不压低已有超出上限的生命值）；
/// - 中毒扣血对存活目标（`hp > 0`）最低保留 `1` HP，不直接致死；
/// - `hp == 0` 时仍推进效果计时但不改变生命值；
/// - `delta` 为相对入参 `hp` 的有符号净变化量。
pub(super) fn apply_effect_tick_hp(
    hp: u32,
    max_hp: u32,
    elapsed_ms: u64,
    effects: &mut StatusEffects,
) -> (u32, i64) {
    let tick = effects.tick(elapsed_ms);
    if hp == 0 {
        return (0, 0);
    }
    let healed = if tick.heal > 0 {
        hp.saturating_add(tick.heal).min(max_hp.max(hp))
    } else {
        hp
    };
    let after_poison = if tick.poison_damage > 0 {
        healed.saturating_sub(tick.poison_damage).max(1)
    } else {
        healed
    };
    let delta = i64::from(after_poison) - i64::from(hp);
    (after_poison, delta)
}

#[cfg(test)]
mod tests;
