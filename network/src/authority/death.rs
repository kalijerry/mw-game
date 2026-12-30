//! 服务端伤害与死亡的规划：体征域判定，死后在同一次提交里办完遗物，与单机行为一致。
//!
//! 流程只在宿主内存里推演，不改任何状态（提交见 `death_commit`）：
//! 1. 在只含这一名玩家的体征副本上经 `run_life` 的 `Damage` 扣血，体征域给出是否死亡与死亡序号；
//! 2. 若致死，先核对手持图腾；扣除图腾与保命状态合入第一步。未获保护才在副本上经
//!    `run_life` 的 `Die` 办遗物：生存模式放一个遗物箱并搬走背包，
//!    创造模式和开了 `/keepinventory` 时只标记；放不下的留在背包。落点按 `death_site` 选，用服务端权威位姿，
//!    掉出世界（脚底低于 y=1）的死亡与单机一样改在世界出生点；
//! 3. 没有可用落点（或没登记箱子方块）时改走 `death_scatter`，物品作为掉落物散在原地。
//!
//! 伤害与遗物合成一份体征差量（修订加一），避免“死了没办”的中间态；无法办完时整次拒绝。
//! `plan_tick` 与伤害共用这套规划：推进里的死亡同样在本次提交办完遗物，饮食随体征同一步推进。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::death_commit::{HurtPlan, Step};
use super::death_query::DeathNotice;
use super::death_scatter;
use super::death_site::{self, OnlyCell};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Result};
use mw_actions::base::BaseViews;
use mw_actions::life::{run_life, LifeAction, LifeRequest, LifeStages, LifeViews};
use mw_coord::{coord, Coord};
use mw_journal::Handoff;
use mw_mod_diet::Diets;
use mw_mod_drops::DROPS_ID;
use mw_mod_environment::EnvironmentState;
use mw_mod_player::Mode;
use mw_mod_vitals::{DamageSource, Surroundings, VitalsState};
use mw_session::PlayerId;
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS};
mod plan_relic;
mod totem;
#[cfg(test)]
mod totem_tests;

/// 环境域的默认空视图，只为凑齐 `LifeViews`。
pub(super) fn env_stub() -> Result<EnvironmentState> {
    let day = Environment::new(DEFAULT_DAY_MS).map_err(|e| anyhow!("environment: {e:?}"))?;
    Ok(EnvironmentState::new(day, WeatherRegistry::new(), 0))
}

fn request(player: PlayerId, now_ms: u64, action: LifeAction) -> LifeRequest {
    LifeRequest {
        player: player.0,
        op: 0,
        now_ms,
        seq: 0,
        action,
        expect: Vec::new(),
    }
}

impl AuthorityState {
    /// 推演对 `player` 的一次伤害；不改状态。玩家不在场、已死亡或点数为 0 时拒绝。
    ///
    /// 创造模式下除 [`DamageSource::Command`] 外一律免伤，返回空计划。
    pub(super) fn plan_hurt(
        &self,
        player: PlayerId,
        amount: u32,
        cause: DamageSource,
    ) -> Result<HurtPlan> {
        ensure!(amount > 0, "damage must be positive");
        let rec = self
            .life
            .vitals
            .rec(player.0)
            .cloned()
            .ok_or_else(|| anyhow!("player not present"))?;
        ensure!(!rec.is_dead(), "player already dead");
        let core = self
            .players
            .state
            .core(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        if (core.mode.has_flight() && cause != DamageSource::Command)
            || super::srv_cmd::gamerule::damage_blocked(self, cause)
        {
            return Ok(HurtPlan::default());
        }
        if let Some(fx) = self.status_effects(player) {
            let amount = match cause {
                DamageSource::Fire | DamageSource::Lava => {
                    super::life_env::adjusted_fire_damage(amount, fx)
                }
                DamageSource::Fall => super::life_env::adjusted_fall_damage(amount, fx),
                DamageSource::Drowning if !super::life_env::should_drown(0, fx) => 0,
                _ => amount,
            };
            if amount == 0 {
                return Ok(HurtPlan::default());
            }
        }
        let (amount, wear_raw) = super::death_armor::mitigate_damage(self, player, amount, cause);
        self.plan_hit(player, LifeAction::Damage { amount, cause }, wear_raw)
    }

    /// 推演 `player` 在 `dt_ms` 游戏毫秒里的体征与饮食推进，期间周围情况 `env` 不变。
    pub(super) fn plan_tick(
        &self,
        player: PlayerId,
        dt_ms: u32,
        env: Surroundings,
        activity: mw_mod_diet::Activity,
    ) -> Result<HurtPlan> {
        ensure!(
            self.life.vitals.rec(player.0).map(|r| r.is_dead()) == Some(false),
            "player absent or dead"
        );
        let tick = LifeAction::Tick {
            dt_ms,
            env,
            sprinting: activity.sprint_mm > 0 || activity.sprint_jumps > 0,
            activity,
        };
        self.plan_hit(player, tick, None)
    }

    /// 伤害或推进：体征域判定，死了就接着办遗物。
    fn plan_hit(
        &self,
        player: PlayerId,
        action: LifeAction,
        wear_raw: Option<u32>,
    ) -> Result<HurtPlan> {
        let rec = self
            .life
            .vitals
            .rec(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        let before_hp = rec.health();
        let core = self
            .players
            .state
            .core(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        let mut plan = HurtPlan::default();
        let now = self.world.now_ms();
        let diet = self.life.diets.view(player.0, core.mode.has_flight());
        let env = env_stub()?;
        let mut scratch = VitalsState::new(self.life.vitals.state.config().clone());
        scratch.insert(player.0, rec.clone(), now);
        let direct_cause = match action {
            LifeAction::Damage { cause, .. } => cause,
            _ => DamageSource::Other,
        };
        let snap = self.players.snap(player, None::<[f64; 3]>);
        let empty_terrain = LocalTerrain::gather(
            self.terrain_snapshot()?,
            &self.catalog.block_table,
            &self.chunk_revs,
            [0; 3],
            [-1; 3],
        );
        let boxes = self.chests.snap(&[]);
        let drops = DropsSnap::new(None, 0);
        let views = LifeViews {
            base: BaseViews {
                player: &snap,
                terrain: &empty_terrain,
                containers: &boxes,
                drops: &drops,
                gate: &mw_runtime::action::OpenGate,
            },
            vitals: &scratch,
            diet: &diet,
            env: &env,
        };
        let out = run_life(&views, &request(player, now, action))
            .map_err(|r| anyhow!("vitals action rejected: {r:?}"))?;
        let [_, died, seq @ ..] = out.output.as_slice() else {
            bail!("unexpected damage receipt");
        };
        let LifeStages {
            mut vitals,
            diet,
            last_hit,
            ..
        } = out.stages;
        let player_stage = match last_hit.filter(|hit| hit.died) {
            Some(hit) => self.plan_totem(player, core, rec, hit, &mut vitals)?,
            None => None,
        };
        let cause = last_hit.map_or(direct_cause, |hit| hit.source);
        let after_hp = vitals.get(player.0).map_or(before_hp, |r| r.health());
        let taken = before_hp.saturating_sub(after_hp);
        let hit_landed = *died != 0 || taken > 0;
        (plan.hit_landed, plan.taken, plan.cause) = (hit_landed, taken, cause);
        let protected = player_stage.is_some();
        plan.steps = vec![Step {
            player: player_stage.unwrap_or_default(),
            vitals: Some((vitals, None)),
            diet: Some(diet),
            ..Step::default()
        }];
        if *died != 0 && !protected {
            let seq = u64::from_le_bytes(seq.try_into().map_err(|_| anyhow!("damage receipt"))?);
            let (vitals, _) = plan.steps[0]
                .vitals
                .take()
                .expect("lethal hit must be staged");
            mw_mod_vitals::commit(&mut scratch, vitals, now);
            plan.died = true;
            self.plan_relic(player, (seq, cause), scratch, &mut plan)?;
        }
        if let (true, Some(raw)) = (hit_landed, wear_raw) {
            super::death_armor::apply_armor_wear(self, player, raw, &mut plan.steps[0].player)?;
        }
        Ok(plan)
    }

    pub(super) fn terrain_snapshot(&self) -> Result<&TerrainSnapshot> {
        self.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map(|(_, s)| s)
            .ok_or_else(|| anyhow!("terrain unavailable"))
    }
}
