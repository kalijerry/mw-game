//! 体征推进用的周围情况：按玩家的权威位置读地形，判断熔岩、水、头卡方块与虚空。
//!
//! 判法与单机一致：身体取脚上 0.4 格，头取当前姿态的眼高；流体种类从方块注册表的 `fluid_class` 读取；
//! 头所在格实心且不透明算卡进方块；脚低于 `VOID_Y` 算掉进虚空。
//! 没有在线位置（没有验证过的位姿）、创造模式或不在当前维度时只给默认值，不判伤害。
//! 自然回复一项由 `run_life` 按饮食域覆盖，这里不管。

use super::act_terrain::LocalTerrain;
use super::block_table::reference;
use super::state::AuthorityState;
use mw_coord::Coord;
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
        let base_air = self.vitals.state.config().max_air_ms;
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
        let here = self.cur_dim.is_main() && self.dims.current(player).dim.is_main();
        let mut env = match (self.player_feet(player), creative, here) {
            (Some(feet), false, true) => {
                let eye = self.player_pose(player).map_or_else(
                    || f64::from(Posture::Standing.eye_height()),
                    |pose| super::presence::motion::eye_height(&pose),
                );
                self.surroundings_eyed(feet, eye).unwrap_or(calm)
            }
            _ => calm,
        };
        env.max_air_ms = max_air_ms;
        env.fire_resist = self.players.state.core(player.0).map_or(0, |c| {
            c.active().loadout(self.players.registry()).fire_resist()
        });
        env.regen_percent = self.diet_buffs(player).regen_percent();
        env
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
        let terrain = LocalTerrain::gather(snap, &self.block_table, &self.chunk_revs, lo, hi);
        let kind = |dy: f64| {
            let at = [feet[0], feet[1] + dy, feet[2]].map(|c| c.floor() as Coord);
            let id = terrain
                .block(at)
                .and_then(|b| self.block_names.get(b.0 as usize))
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

/// 按定时状态效果修正火焰与岩浆伤害：防火生效时免疫（返回 `0`），否则原样返回。
#[allow(dead_code)]
pub(super) fn adjusted_fire_damage(raw_dmg: u32, effects: &StatusEffects) -> u32 {
    if effects.fire_damage_multiplier() == 0.0 {
        0
    } else {
        raw_dmg
    }
}

/// 按定时状态效果修正跌落伤害：缓降生效时免摔伤（返回 `0`），否则原样返回。
#[allow(dead_code)]
pub(super) fn adjusted_fall_damage(raw_dmg: u32, effects: &StatusEffects) -> u32 {
    if effects.fall_damage_negated() {
        0
    } else {
        raw_dmg
    }
}

/// 判断氧气耗尽后是否应当溺水：水下呼吸生效时免溺水，否则仅在 `air == 0` 时溺水。
#[allow(dead_code)]
pub(super) fn should_drown(air: u32, effects: &StatusEffects) -> bool {
    air == 0 && !effects.has(StatusKind::WaterBreathing)
}

/// 推进定时状态效果容器并返回 `(new_hp, delta)`：
/// - 再生回复封顶到 `max_hp`（不压低已有超出上限的生命值）；
/// - 中毒扣血对存活目标（`hp > 0`）最低保留 `1` HP，不直接致死；
/// - `hp == 0` 时仍推进效果计时但不改变生命值；
/// - `delta` 为相对入参 `hp` 的有符号净变化量。
#[allow(dead_code)]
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
