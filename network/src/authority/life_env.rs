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
use mw_mod_vitals::Surroundings;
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
